use crate::engine::fight::versions::{AbsorbHurtMapLayout, FightVersion};
use crate::engine::manager::{
    ex_point::{ExPointApplyResult, ExPointKind, ExPointMaxApplyResult, ExPointMaxWire},
    hp::DamageEffectKind,
};

use super::*;

#[test]
fn emitter_create_uses_the_canonical_activation_identity() {
    let effect = EffectPacket::emitter_create();

    assert_eq!(effect.target_id, Some(0));
    assert_eq!(effect.effect_type, Some(EffectType::Emittercreate as i32));
    assert_eq!(effect.effect_num, Some(1));
    assert_eq!(effect.entity, Some(emitter::activation_entity()));
    assert_eq!(effect.emitter_info, Some(EmitterInfo { energy: Some(0) }));
}

#[test]
fn clear_universal_card_is_owned_by_the_player_team() {
    assert_eq!(EffectPacket::clear_universal_card().team_type, Some(1));
}

#[test]
fn paper_circle_card_removal_tracks_each_live_hand_position() {
    let effects = EffectPacket::paper_circle_card_remove(10, &[3, 4, 7]);

    assert_eq!(effects.len(), 3);
    assert!(effects.iter().all(|effect| {
        effect.target_id == Some(10)
            && effect.effect_type == Some(EffectType::Zxqremovecard as i32)
            && effect.reserve_str.is_none()
    }));
    assert_eq!(
        effects
            .iter()
            .filter_map(|effect| effect.effect_num)
            .collect::<Vec<_>>(),
        vec![4, 4, 6]
    );
}

#[test]
fn special_moxie_cap_projects_the_captured_snapshot() {
    let effect = EffectPacket::ex_point_max(ExPointMaxApplyResult {
        target_uid: -1,
        before: 5,
        requested_delta: 7,
        applied_delta: 7,
        after: 12,
        wire: ExPointMaxWire::Special {
            max_add: 7,
            ultimate_cost_offset: 3,
        },
    });

    assert_eq!(effect.target_id, Some(-1));
    assert_eq!(effect.effect_type, Some(EffectType::Spexpointmaxadd as i32));
    assert_eq!(effect.effect_num, Some(0));
    assert_eq!(effect.reserve_str.as_deref(), Some("7#3"));
}

#[test]
fn conduit_skill_group_change_keeps_the_exact_behavior_key() {
    let effect = EffectPacket::conduit_group_selected(10, 1, 3, 60293);

    assert_eq!(effect.target_id, Some(10));
    assert_eq!(
        effect.effect_type,
        Some(EffectType::Deviceskillindex as i32)
    );
    assert_eq!(effect.effect_num, Some(3));
    assert_eq!(effect.config_effect, Some(60293));
}

#[test]
fn hp_change_uses_damage_or_heal_effect_type() {
    let damage = EffectPacket::hp_with_hurt_info_layout(
        HpChange {
            target_uid: 1,
            before: 10,
            delta: -3,
            after: 7,
            max: 10,
            config_effect: 9,
            hurt: None,
            assassinate: false,
            effect_type: 0,
            display_amount: None,
            hurt_merge_flag: 0,
            deadly_poison: None,
        },
        FightVersion::V6,
        AbsorbHurtMapLayout::default(),
    );
    let heal = EffectPacket::hp_with_hurt_info_layout(
        HpChange {
            target_uid: 1,
            before: 7,
            delta: 2,
            after: 9,
            max: 10,
            config_effect: 8,
            hurt: None,
            assassinate: false,
            effect_type: 0,
            display_amount: None,
            hurt_merge_flag: 0,
            deadly_poison: None,
        },
        FightVersion::V6,
        AbsorbHurtMapLayout::default(),
    );
    let overheal = EffectPacket::hp_with_hurt_info_layout(
        HpChange {
            target_uid: 1,
            before: 10,
            delta: 0,
            after: 10,
            max: 10,
            config_effect: 0,
            hurt: None,
            assassinate: false,
            effect_type: 0,
            display_amount: Some(2),
            hurt_merge_flag: 0,
            deadly_poison: None,
        },
        FightVersion::V6,
        AbsorbHurtMapLayout::default(),
    );

    assert_eq!(damage.effect_type, Some(EffectType::Damage as i32));
    assert_eq!(damage.effect_num, Some(3));
    assert_eq!(damage.config_effect, Some(9));
    assert_eq!(heal.effect_type, Some(EffectType::Heal as i32));
    assert_eq!(heal.effect_num, Some(2));
    assert_eq!(overheal.effect_type, Some(EffectType::Heal as i32));
    assert_eq!(overheal.effect_num, Some(2));
}

#[test]
fn crit_is_encoded_by_effect_type() {
    let damage = EffectPacket::hp_with_hurt_info_layout(
        HpChange {
            target_uid: 1,
            before: 10,
            delta: -3,
            after: 7,
            max: 10,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: 2,
                is_crit: true,
                career_restraint: false,
                reduce_hp: -3,
                effect_id: 3,
                skill_id: 3,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            }),
            assassinate: false,
            effect_type: 0,
            display_amount: None,
            hurt_merge_flag: 0,
            deadly_poison: None,
        },
        FightVersion::V6,
        AbsorbHurtMapLayout::default(),
    );

    assert_eq!(damage.effect_type, Some(EffectType::Crit as i32));
    assert_eq!(damage.buff_act_id, Some(0));
    assert_eq!(damage.reserve_id, Some(0));
    assert_eq!(damage.team_type, Some(0));
    assert_eq!(damage.effect_num1, Some(0));
    let hurt = damage.hurt_info.unwrap();
    assert_eq!(hurt.reduce_hp, Some(-3));
    assert_eq!(hurt.critical, None);
    assert_eq!(hurt.effect_id, Some(0));
    assert_eq!(hurt.skill_id, Some(0));
}

#[test]
fn career_restraint_projection_follows_damage_origin() {
    let project = |damage_from, career_restraint, effect_id, skill_id| {
        EffectPacket::hp_with_hurt_info_layout(
            HpChange {
                target_uid: 1,
                before: 10,
                delta: -3,
                after: 7,
                max: 10,
                config_effect: 0,
                hurt: Some(HurtInfoData {
                    from_uid: 2,
                    is_crit: false,
                    career_restraint,
                    reduce_hp: -3,
                    effect_id,
                    skill_id,
                    damage_from,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: 0,
                    display_amount: None,
                }),
                assassinate: false,
                effect_type: 0,
                display_amount: None,
                hurt_merge_flag: 0,
                deadly_poison: None,
            },
            FightVersion::V6,
            AbsorbHurtMapLayout::default(),
        )
        .hurt_info
        .unwrap()
        .career_restraint
    };

    assert_eq!(project(HurtDamageFromType::SkillEffect, true, 1, 1), None);
    assert_eq!(project(HurtDamageFromType::Buff, true, 1, 1), None);
    assert_eq!(project(HurtDamageFromType::ShareHurt, true, 1, 1), None);
    assert_eq!(
        project(HurtDamageFromType::ShareHurt, false, 0, 0),
        Some(false)
    );
    assert_eq!(project(HurtDamageFromType::Skill, false, 0, 0), Some(false));
    assert_eq!(project(HurtDamageFromType::Skill, true, 0, 0), Some(true));
}

#[test]
fn version7_damage_projects_committed_toughness_delta() {
    use crate::engine::manager::toughness::{ToughnessChange, ToughnessState};

    let before = ToughnessState {
        value: 20,
        point: 3,
        segment_value: 100,
        max_point: 3,
        team_type: 2,
        broken: false,
    };
    let after = ToughnessState {
        value: 90,
        point: 2,
        segment_value: 100,
        max_point: 3,
        team_type: 2,
        broken: false,
    };
    let effect = EffectPacket::hp_with_hurt_info_and_toughness_layout(
        HpChange {
            target_uid: -1,
            before: 1_000,
            delta: -30,
            after: 970,
            max: 1_000,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: 1,
                is_crit: false,
                career_restraint: true,
                reduce_hp: -30,
                effect_id: 0,
                skill_id: 1,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            }),
            assassinate: false,
            effect_type: 0,
            display_amount: None,
            hurt_merge_flag: 3,
            deadly_poison: None,
        },
        Some(ToughnessChange {
            target_uid: -1,
            before,
            reduction: 30,
            value_delta: -70,
            point_delta: 1,
            after,
            broke: false,
        }),
        FightVersion::V7,
        AbsorbHurtMapLayout::default(),
    );

    let hurt = effect.hurt_info.unwrap();
    assert_eq!(hurt.toughness_value, Some(-70));
    assert_eq!(hurt.toughness_point, Some(1));
    assert_eq!(hurt.broken, Some(false));
    assert_eq!(hurt.hurt_merge_flag, Some(3));
}

#[test]
fn toughness_recovery_uses_the_captured_point_and_segment_payload() {
    let effect =
        EffectPacket::toughness_recover(crate::engine::manager::toughness::ToughnessRecovery {
            target_uid: -1,
            point: 3,
            value: 60_900,
            config_effect: 60_287,
            team_type: 2,
        });

    assert_eq!(effect.target_id, Some(-1));
    assert_eq!(
        effect.effect_type,
        Some(EffectType::Toughnessrecover as i32)
    );
    assert_eq!(effect.reserve_str.as_deref(), Some("3,60900"));
    assert_eq!(effect.config_effect, Some(60_287));
    assert_eq!(effect.team_type, Some(2));
}

#[test]
fn fully_absorbed_buff_damage_keeps_its_exact_buff_act_opcode() {
    let effect = EffectPacket::fully_absorbed_damage_with_toughness_layout(
        20,
        DamageRecord {
            amount: 400,
            config_effect: 0,
            effect_kind: DamageEffectKind::Genesis,
            typed_attack: None,
            assassinate: false,
            ignore_riposte: false,
            hurt_merge_flag: 0,
            hurt: HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: 721,
                buff_uid: 82,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: Some(400),
            },
        },
        None,
        FightVersion::V6,
        AbsorbHurtMapLayout::default(),
    );

    assert_eq!(effect.effect_num, Some(0));
    assert_eq!(effect.buff_act_id, Some(721));
    assert_eq!(effect.hurt_info.as_ref().unwrap().buff_act_id, Some(721));
}

#[test]
fn assassinate_is_carried_by_the_damage_change() {
    let effect = EffectPacket::hp_with_hurt_info_layout(
        HpChange {
            target_uid: -1,
            before: 1_000,
            delta: -500,
            after: 500,
            max: 1_000,
            config_effect: -1,
            hurt: Some(HurtInfoData {
                from_uid: 10,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 31220131,
                skill_id: 31220131,
                damage_from: HurtDamageFromType::Skill,
                buff_act_id: 0,
                buff_uid: 0,
                hurt_effect_type: 0,
                display_amount: None,
            }),
            assassinate: true,
            effect_type: 0,
            display_amount: Some(500),
            hurt_merge_flag: 0,
            deadly_poison: None,
        },
        FightVersion::V6,
        AbsorbHurtMapLayout::default(),
    );

    assert_eq!(effect.effect_num1, Some(1));
    assert_eq!(effect.hurt_info.unwrap().assassinate, Some(true));
}

#[test]
fn powerful_poison_round_end_damage_projects_reserve_id_one() {
    let make = |buff_act_id: i32| {
        EffectPacket::hp_with_hurt_info_layout(
            HpChange {
                target_uid: -5,
                before: 10_000,
                delta: -7_058,
                after: 2_942,
                max: 10_000,
                config_effect: 0,
                hurt: Some(HurtInfoData {
                    from_uid: 10,
                    is_crit: true,
                    career_restraint: false,
                    reduce_hp: -7_058,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id,
                    buff_uid: 1232,
                    hurt_effect_type: EffectType::Origincrit as i32,
                    display_amount: Some(7_058),
                }),
                assassinate: false,
                effect_type: 0,
                display_amount: Some(7_058),
                hurt_merge_flag: 0,
                deadly_poison: None,
            },
            FightVersion::V7,
            AbsorbHurtMapLayout::default(),
        )
    };

    assert_eq!(make(1105).reserve_id, Some(1));
    assert_eq!(make(1110).reserve_id, Some(0));
    assert_eq!(make(803).reserve_id, Some(0));
}

#[test]
fn direct_power_change_uses_delta_without_a_power_snapshot() {
    let effect = EffectPacket::eureka(EurekaApplyResult {
        source_uid: 1,
        target_uid: 1,
        power_id: 1,
        before: 0,
        requested_delta: 4,
        applied_delta: 4,
        after: 4,
        overflow: 0,
        max: 8,
        effect_type: EffectType::Powerchange as i32,
    });

    assert_eq!(effect.effect_num, Some(4));
    assert_eq!(effect.config_effect, Some(1));
    assert!(effect.power_info.is_none());
}

#[test]
fn ordinary_ex_point_spend_is_a_change_not_a_buff_act_delete() {
    let change = ExPointApplyResult {
        spent: false,
        source_uid: 1,
        target_uid: 1,
        kind: ExPointKind::Common,
        before: 5,
        requested_delta: -5,
        applied_delta: -5,
        after: 0,
        overflow: 0,
        cap: 5,
        effect_type: 0,
        config_effect: 0,
    };

    assert_eq!(
        ex_point_effect_type(change),
        EffectType::Expointchange as i32
    );
}

#[test]
fn buff_update_and_delete_preserve_manager_snapshot_without_scalar_buff_id() {
    use crate::engine::manager::buff::{BuffRemoveResult, BuffUpdateResult};
    use sonettobuf::BuffInfo;

    let before = BuffInfo {
        uid: Some(2),
        buff_id: Some(101),
        layer: Some(1),
        ..Default::default()
    };
    let after = BuffInfo {
        duration: Some(1),
        layer: Some(3),
        ..before.clone()
    };

    let update = [EffectPacket::buff_update(&BuffUpdateResult {
        source_uid: 0,
        target_uid: 10,
        before,
        after: after.clone(),
        added_totals: None,
    })];
    let delete = [EffectPacket::buff_delete(&BuffRemoveResult {
        target_uid: 10,
        before_amount: 1,
        buff: after,
        effective: true,
        config_effect: 0,
        delete_reason: None,
        depleted: false,
        fixed_max_hp_delta: 0,
        removed_act_state: None,
        expiry: crate::engine::event::payload::BuffExpiry::None,
    })];

    assert_eq!(update[0].effect_type, Some(EffectType::Buffupdate as i32));
    assert_eq!(update[0].effect_num, Some(0));
    assert_eq!(update[0].buff.as_ref().unwrap().buff_id, Some(101));
    assert_eq!(delete[0].effect_type, Some(EffectType::Buffdel as i32));
    assert_eq!(delete[0].effect_num1, Some(0));
    assert_eq!(delete[0].buff.as_ref().unwrap().duration, Some(1));

    let depleted = EffectPacket::buff_delete(&BuffRemoveResult {
        target_uid: 10,
        before_amount: 3,
        buff: BuffInfo {
            duration: Some(1),
            ..Default::default()
        },
        effective: true,
        config_effect: 0,
        delete_reason: None,
        depleted: true,
        fixed_max_hp_delta: 0,
        removed_act_state: None,
        expiry: crate::engine::event::payload::BuffExpiry::None,
    });
    assert_eq!(depleted.buff.unwrap().duration, Some(1));

    let inactive = EffectPacket::buff_delete(&BuffRemoveResult {
        target_uid: 10,
        before_amount: 1,
        buff: BuffInfo::default(),
        effective: false,
        config_effect: 0,
        delete_reason: None,
        depleted: false,
        fixed_max_hp_delta: 0,
        removed_act_state: None,
        expiry: crate::engine::event::payload::BuffExpiry::None,
    });
    assert_eq!(
        inactive.effect_type,
        Some(EffectType::Buffdelnoeffect as i32)
    );
}

#[test]
fn duration_only_refresh_does_not_emit_an_attribute_marker() {
    crate::test_support::init_config();
    let before = BuffInfo {
        uid: Some(2),
        buff_id: Some(530000112),
        duration: Some(2),
        ..Default::default()
    };
    let after = BuffInfo {
        duration: Some(1),
        ..before.clone()
    };
    let effects = EffectPacket::buff_changes(&crate::engine::manager::buff::BuffReplaceResult {
        removed: Vec::new(),
        added: None,
        refreshed: vec![BuffUpdateResult {
            source_uid: 0,
            target_uid: 10,
            before,
            after,
            added_totals: None,
        }],
        rejected: None,
        fanout: Vec::new(),
    });

    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![Some(EffectType::Buffupdate as i32)]
    );
}

#[test]
fn capped_timed_layer_refresh_keeps_command_marker_without_transaction_event() {
    use crate::engine::{
        manager::{
            buff::{BuffCommand, BuffConsume, BuffGrant, BuffManager, BuffSelector, DepletedBuff},
            hp::HpManager,
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(40),
                    buff_id: Some(434121),
                    from_uid: Some(10),
                    layer: Some(12),
                    duration: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut hp = HpManager::default();
    hp.seed(&fight);
    let mut buffs = BuffManager::default();
    buffs.seed(&fight);
    let changes = buffs
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 434121,
                amount: Some(6),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();

    let effects = EffectPacket::recorded_buff_changes(&changes);

    assert!(!changes.events().iter().any(|event| matches!(
        event,
        crate::engine::event::payload::BattleEvent::BuffChanged(_)
    )));
    assert_eq!(
        effects
            .iter()
            .map(|effect| (
                effect.effect_type,
                effect.buff.as_ref().and_then(|buff| buff.duration)
            ))
            .collect::<Vec<_>>(),
        vec![
            (Some(EffectType::Buffupdate as i32), Some(3)),
            (Some(EffectType::Buffupdate as i32), Some(3)),
            (Some(EffectType::Attr as i32), None),
        ]
    );

    let unchanged = buffs
        .execute(
            &hp,
            BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 434121,
                amount: Some(6),
                occurrences: 1,
                child_uid_reservations: 0,
            }),
        )
        .unwrap();
    assert!(!unchanged.events().iter().any(|event| matches!(
        event,
        crate::engine::event::payload::BattleEvent::BuffChanged(_)
    )));
    assert_eq!(
        EffectPacket::recorded_buff_changes(&unchanged)
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(EffectType::Buffupdate as i32),
            Some(EffectType::Buffupdate as i32),
            Some(EffectType::Attr as i32),
        ]
    );

    let persistent_fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(41),
                    buff_id: Some(433911),
                    from_uid: Some(10),
                    layer: Some(3),
                    duration: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut persistent_hp = HpManager::default();
    persistent_hp.seed(&persistent_fight);
    let mut persistent_buffs = BuffManager::default();
    persistent_buffs.seed(&persistent_fight);
    let decrement = persistent_buffs
        .execute(
            &persistent_hp,
            BuffCommand::Consume(BuffConsume {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(50014, "DelBuffLayer"),
                },
                target_uid: 10,
                selector: BuffSelector::ExactId(433911),
                amount: 1,
                depleted: DepletedBuff::Keep,
            }),
        )
        .unwrap();
    assert_eq!(
        EffectPacket::recorded_buff_changes(&decrement)
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![Some(EffectType::Buffupdate as i32)]
    );
}

#[test]
fn stack_consumption_does_not_emit_an_attribute_marker() {
    crate::test_support::init_config();
    let before = BuffInfo {
        uid: Some(2),
        buff_id: Some(530000111),
        layer: Some(3),
        ..Default::default()
    };
    let after = BuffInfo {
        layer: Some(2),
        ..before.clone()
    };
    let effects = EffectPacket::buff_changes(&crate::engine::manager::buff::BuffReplaceResult {
        removed: Vec::new(),
        added: None,
        refreshed: vec![BuffUpdateResult {
            source_uid: 0,
            target_uid: 10,
            before,
            after,
            added_totals: None,
        }],
        rejected: None,
        fanout: Vec::new(),
    });

    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![Some(EffectType::Buffupdate as i32)]
    );
}

#[test]
fn stack_refresh_emits_configured_refresh_markers() {
    crate::test_support::init_config();
    let before = BuffInfo {
        uid: Some(2),
        buff_id: Some(31130122),
        layer: Some(1),

        ..Default::default()
    };
    let after = BuffInfo {
        layer: Some(2),
        ..before.clone()
    };
    let effects = EffectPacket::buff_changes(&crate::engine::manager::buff::BuffReplaceResult {
        removed: Vec::new(),
        added: None,
        refreshed: vec![BuffUpdateResult {
            source_uid: 0,
            target_uid: 10,
            before,
            after,
            added_totals: None,
        }],
        rejected: None,
        fanout: Vec::new(),
    });

    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(EffectType::Buffupdate as i32),
            Some(EffectType::None as i32)
        ]
    );
}

#[test]
fn scene_change_updates_the_scene_parameter_before_switching() {
    let [parameter, change] = EffectPacket::scene_change(14501);

    assert_eq!(
        parameter.effect_type,
        Some(EffectType::Fightparamchange as i32)
    );
    assert_eq!(parameter.reserve_str.as_deref(), Some("16#14501"));
    assert_eq!(change.effect_type, Some(EffectType::Changescene as i32));
    assert_eq!(change.effect_num, Some(14501));
}

#[test]
fn channel_buff_grants_emit_add_none_marker_after_buff_add() {
    use crate::engine::manager::{buff::BuffManager, hp::HpManager};

    crate::test_support::init_config();
    let hp = HpManager::default();
    for buff_id in [31070131, 31280115, 31350122] {
        let mut manager = BuffManager::default();
        manager.seed(&sonettobuf::Fight {
            version: Some(7),
            ..Default::default()
        });
        let granted = manager.add_replacing_excluded(&hp, 10, 10, buff_id, 0);
        let effects = EffectPacket::buff_changes(&granted);
        assert_eq!(
            effects
                .iter()
                .map(|effect| effect.effect_type)
                .collect::<Vec<_>>(),
            vec![
                Some(EffectType::Buffadd as i32),
                Some(EffectType::None as i32),
            ],
            "unexpected wire markers for buff {buff_id}"
        );
        assert_eq!(effects[1].target_id, Some(10));
        assert_eq!(effects[1].config_effect, Some(0));
    }
}

#[test]
fn buff_snapshot_marker_projects_explicit_config_effect_only_when_attributed() {
    use crate::engine::{
        manager::{
            BattleManagers,
            buff::{BuffCommand, BuffSetState},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
                buffs: vec![
                    BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30800141),
                        from_uid: Some(10),
                        act_common_params: Some("770#1000#3489".to_owned()),
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(21),
                        buff_id: Some(31100551),
                        from_uid: Some(10),
                        act_common_params: Some("897#1".to_owned()),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);

    let behavior_cleared = managers
        .execute_buff(BuffCommand::SetStateSnapshotWithConfigEffect {
            update: BuffSetState {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60040, "ClearInjuryBankBuffOriginDamage"),
                },
                target_uid: 10,
                buff_uid: 20,
                ex_info: None,
                params: Some("770#0#3489".to_owned()),
                act_info: None,
            },
            config_effect: 60040,
        })
        .unwrap();
    let behavior_effects = EffectPacket::recorded_buff_changes(&behavior_cleared);
    assert_eq!(behavior_effects.len(), 1);
    assert_eq!(
        behavior_effects[0].effect_type,
        Some(EffectType::Storageinjury as i32)
    );
    assert_eq!(behavior_effects[0].config_effect, Some(60040));

    let unattributed_behavior = managers
        .execute_buff(BuffCommand::SetStateSnapshot(BuffSetState {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60154, "AddRedOrBlueCount"),
            },
            target_uid: 10,
            buff_uid: 21,
            ex_info: None,
            params: Some("897#1#2".to_owned()),
            act_info: None,
        }))
        .unwrap();
    let unattributed_effects = EffectPacket::recorded_buff_changes(&unattributed_behavior);
    assert_eq!(unattributed_effects.len(), 1);
    assert_eq!(
        unattributed_effects[0].effect_type,
        Some(EffectType::Redorbluecountchange as i32)
    );
    assert_eq!(unattributed_effects[0].config_effect, Some(0));

    let buff_act_updated = managers
        .execute_buff(BuffCommand::SetStateSnapshot(BuffSetState {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(770, "InjuryBank"),
            },
            target_uid: 10,
            buff_uid: 20,
            ex_info: None,
            params: Some("770#500#3489".to_owned()),
            act_info: None,
        }))
        .unwrap();
    let buff_act_effects = EffectPacket::recorded_buff_changes(&buff_act_updated);
    assert_eq!(buff_act_effects.len(), 1);
    assert_eq!(
        buff_act_effects[0].effect_type,
        Some(EffectType::Storageinjury as i32)
    );
    assert_eq!(buff_act_effects[0].config_effect, Some(0));
}
