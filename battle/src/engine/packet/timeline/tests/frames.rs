use super::*;

#[test]
fn depleting_a_nonfinal_segment_projects_damage_then_restored_hp() {
    use crate::engine::manager::hp::{HpCommand, HpCommandError, HpDamage};

    crate::test_support::init_config();
    let attr = HeroAttribute {
        hp: Some(100),
        multi_hp_idx: Some(0),
        multi_hp_num: Some(2),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(30),
                attr: Some(attr),
                base_attr: Some(attr),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let hit = HpDamage {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(1, "Damage"),
        },
        source_uid: 10,
        target_uid: -1,
        amount: 70,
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
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::Skill,
            buff_act_id: 0,
            buff_uid: 0,
            hurt_effect_type: EffectType::Damage as i32,
            display_amount: None,
        },
        leech: None,
    };
    for damage_from in [HurtDamageFromType::SkillEffect, HurtDamageFromType::Buff] {
        let unproven = HpDamage {
            hurt: HurtInfoData {
                damage_from,
                ..hit.hurt
            },
            ..hit
        };
        assert_eq!(
            managers.execute_hp(HpCommand::Damage(unproven)),
            Err(HpCommandError::UnsupportedSegmentLoss {
                target_uid: -1,
                origin: hit.origin,
            })
        );
        assert_eq!(managers.hp.current(-1), 30);
        assert_eq!(managers.hp.segment(-1), Some(1));
    }
    let changes = managers.execute_hp(HpCommand::Damage(hit)).unwrap();
    assert_eq!(changes.applied_damage(), 30);
    assert!(!changes.caused_death());
    let effects = project_change_for_test(&BattleChange::Hp(Box::new(changes))).unwrap();

    assert_eq!(effects.len(), 2);
    assert_eq!(effects[0].effect_type, Some(EffectType::Damage as i32));
    assert_eq!(
        effects[1].effect_type,
        Some(EffectType::Multihpchange as i32)
    );
    let entity = effects[1].entity.as_ref().unwrap();
    assert_eq!(entity.uid, Some(-1));
    assert_eq!(entity.current_hp, Some(100));
    for attr in [
        entity.attr.as_ref().unwrap(),
        entity.base_attr.as_ref().unwrap(),
    ] {
        assert_eq!(attr.multi_hp_idx, Some(1));
        assert_eq!(attr.multi_hp_num, Some(2));
    }
}

fn attr_max_hp_change(
    source_uid: i64,
    target_uid: i64,
    before_current: i32,
    after_current: i32,
    delta: i32,
) -> BattleChange {
    BattleChange::Hp(Box::new(HpChanges {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(100, "Attr"),
        },
        source_uid,
        target_uid,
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
        max_hp: Some(MaxHpChange {
            target_uid,
            before_current,
            before_max: 100,
            delta,
            after_current,
            after_max: 100 + delta,
            replaced_removal: false,
            source_max_hp: None,
        }),
        hp: None,
        requested_loss: None,
        toughness: None,
        kill: None,
        death: None,
        next_segment: None,
        leech: None,
    }))
}

#[test]
fn attr_max_hp_wire_follows_applier_and_real_current_hp_changes() {
    let cases = [
        (10, 10, 100, 120, 20, vec![108, 109, 108, 109], 0),
        (20, 10, 100, 120, 20, vec![108, 109], 0),
        (10, 10, 100, 80, -20, vec![108, 109, 108], 0),
        (20, 10, 100, 80, -20, vec![108], 100),
        (10, 10, 50, 50, -20, vec![108, 108], 0),
    ];

    for (source_uid, target_uid, before_current, after_current, delta, expected, buff_act_id) in
        cases
    {
        let effects = project_change_for_test(&attr_max_hp_change(
            source_uid,
            target_uid,
            before_current,
            after_current,
            delta,
        ))
        .unwrap();

        assert_eq!(
            effects
                .iter()
                .map(|effect| effect.effect_type.unwrap())
                .collect::<Vec<_>>(),
            expected
        );
        assert!(
            effects
                .iter()
                .all(|effect| effect.target_id == Some(target_uid))
        );
        assert!(effects.iter().all(|effect| {
            effect.effect_type != Some(EffectType::Maxhpchange as i32)
                || effect.buff_act_id == Some(buff_act_id)
        }));
    }
}

#[test]
fn semantic_buff_marker_projects_real_damage_kill() {
    let effects = project_change_for_test(&BattleChange::BuffFeatureMarker(BuffMarkerResult::new(
        -1,
        EffectType::Realdamagekill as i32,
        9999,
        0,
    )))
    .unwrap();

    assert_eq!(effects[0].target_id, Some(-1));
    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Realdamagekill as i32)
    );
    assert_eq!(effects[0].effect_num, Some(9999));
}

#[test]
fn raspberry_capacity_at_cap_projects_sync_without_an_hp_change() {
    let result = crate::engine::skill::buff_act::raspberry::CapacityResult::AtCap(
        crate::engine::skill::buff_act::raspberry::CapacityAtCap {
            target_uid: 10,
            buff_uid: 77,
            buff_act_id: 60231,
            current: 2_502,
            cap: 2_502,
            max_hp: 83_400,
        },
    );

    let effects =
        project_change_for_test(&BattleChange::RaspberryCapacity(Box::new(result))).unwrap();

    assert_eq!(effects.len(), 2);
    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffactinfoupdate as i32,
            EffectType::Maxhpchange as i32,
        ]
    );
    assert_eq!(effects[0].target_id, Some(10));
    assert_eq!(effects[0].reserve_id, Some(77));
    assert_eq!(
        effects[0].buff_act_info.as_ref().unwrap().param,
        [2_502, 2_502]
    );
    assert_eq!(effects[1].effect_num, Some(83_400));
    assert_eq!(effects[1].buff_act_id, Some(60231));
    assert!(
        effects
            .iter()
            .all(|effect| effect.effect_type != Some(EffectType::Currenthpchange as i32))
    );
}

#[test]
fn raspberry_capacity_applied_omits_current_hp_change_on_drain_and_emits_on_gain() {
    use crate::engine::skill::buff_act::raspberry::{
        CapacityCommand, CapacityResult, execute_capacity,
    };

    crate::test_support::init_config();
    let run_case = |current_hp: i32, current: i32, delta: i32| {
        let fight = Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(current_hp),
                    attr: Some(HeroAttribute {
                        hp: Some(17_455),
                        ..Default::default()
                    }),
                    buffs: vec![sonettobuf::BuffInfo {
                        buff_id: Some(31250151),
                        uid: Some(77),
                        from_uid: Some(10),
                        act_common_params: Some("1000#2502".to_owned()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let changes = execute_capacity(
            &mut managers,
            CapacityCommand {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(60233, "RaspberryBigSkill"),
                },
                source_uid: 10,
                target_uid: 11,
                buff_uid: 77,
                buff_act_id: 1042,
                current,
                cap: 2_502,
                delta,
            },
        )
        .unwrap();
        project_change_for_test(&BattleChange::RaspberryCapacity(Box::new(
            CapacityResult::Applied(Box::new(changes)),
        )))
        .unwrap()
    };

    let unchanged_drain = run_case(16_209, 0, -1_000);
    assert_eq!(
        unchanged_drain
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffactinfoupdate as i32,
            EffectType::Maxhpchange as i32,
        ]
    );

    let clamped_drain = run_case(17_000, 0, -1_000);
    assert_eq!(
        clamped_drain
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffactinfoupdate as i32,
            EffectType::Maxhpchange as i32,
        ]
    );

    let positive_gain = run_case(16_209, 2_000, 1_000);
    assert_eq!(
        positive_gain
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Currenthpchange as i32,
            EffectType::Buffactinfoupdate as i32,
            EffectType::Maxhpchange as i32,
        ]
    );
    assert_eq!(positive_gain[0].effect_num, Some(17_209));
}

#[test]
fn raspberry_feast_grant_projects_add_state_update_and_capacity_hp_order() {
    use crate::engine::skill::buff_act::raspberry::{FeastGrantCommand, execute_feast_grant};

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(8_717),
                attr: Some(HeroAttribute {
                    hp: Some(33_289),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let changes = execute_feast_grant(
        &mut managers,
        FeastGrantCommand {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60233, "RaspberryBigSkill"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31250121,
            act_id: 1041,
            capacity_act_id: 1042,
            bonus: 1_501,
        },
    )
    .unwrap();
    let buff_uid = changes.buff_uid.expect("expected Shadow Feast buff uid");

    let effects =
        project_change_for_test(&BattleChange::RaspberryFeastGrant(Box::new(changes))).unwrap();

    assert_eq!(
        effects
            .iter()
            .map(|effect| effect.effect_type.unwrap())
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffadd as i32,
            EffectType::None as i32,
            EffectType::Buffactinfoupdate as i32,
            EffectType::Currenthpchange as i32,
            EffectType::Maxhpchange as i32,
        ]
    );
    assert!(effects[0].buff.as_ref().unwrap().act_info.is_empty());
    assert_eq!(effects[2].reserve_id, Some(buff_uid));
    assert_eq!(
        effects[2].buff_act_info.as_ref().unwrap().act_id,
        Some(1041)
    );
    assert_eq!(effects[2].buff_act_info.as_ref().unwrap().param, [1_501]);
    assert_eq!(effects[3].effect_num, Some(10_218));
    assert_eq!(effects[4].effect_num, Some(34_790));
    assert_eq!(effects[4].buff_act_id, Some(1042));
}

#[test]
fn recorded_pre_add_wire_effect_stays_before_buff_add() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut buffs = crate::engine::manager::buff::BuffManager::default();
    buffs.seed(&fight);
    let added = buffs
        .add(
            &crate::engine::manager::hp::HpManager::default(),
            10,
            10,
            7_280_002,
            0,
        )
        .unwrap();

    let effects = EffectPacket::buff_add_direct(&added);

    assert_eq!(
        effects[0].effect_type,
        Some(EffectType::Nuodikarandomattacknum as i32)
    );
    assert_eq!(effects[0].effect_num1, Some(1));
    assert_eq!(effects[1].effect_type, Some(EffectType::Buffadd as i32));
}

#[test]
fn timed_stack_trim_stays_before_the_new_stack() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(100),
                    buff_id: Some(437325),
                    from_uid: Some(10),
                    duration: Some(2),
                    layer: Some(16),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let changes = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 437325,
            amount: Some(2),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    let effects = EffectPacket::recorded_buff_changes(&changes);

    assert_eq!(effects[0].effect_type, Some(EffectType::Buffupdate as i32));
    assert_eq!(effects[0].buff.as_ref().unwrap().layer, Some(14));
    assert_eq!(effects[1].effect_type, Some(EffectType::Buffadd as i32));
    assert_eq!(effects[1].buff.as_ref().unwrap().layer, Some(2));
}

#[test]
fn timed_stack_trim_interleaves_updates_and_removals_in_java_hashmap_bucket_order() {
    crate::test_support::init_config();
    // Case 1: update uid 1465 (bucket 9) precedes removed uid 1261 (bucket 13), post-trim 1735 last.
    // Case 2: removed uid 1264 (bucket 0) precedes update uid 1468 (bucket 12), post-trim 1738 last.
    for (del_uid, upd_uid, merge_uid, expected) in [
        (
            1261_i64,
            1465_i64,
            1735_i64,
            vec![
                (EffectType::Buffupdate as i32, 1465),
                (EffectType::Buffdel as i32, 1261),
                (EffectType::Buffupdate as i32, 1735),
            ],
        ),
        (
            1264_i64,
            1468_i64,
            1738_i64,
            vec![
                (EffectType::Buffdel as i32, 1264),
                (EffectType::Buffupdate as i32, 1468),
                (EffectType::Buffupdate as i32, 1738),
            ],
        ),
    ] {
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![
                        sonettobuf::BuffInfo {
                            uid: Some(del_uid),
                            buff_id: Some(31460002),
                            from_uid: Some(10),
                            duration: Some(1),
                            layer: Some(1),
                            r#type: Some(1),
                            ..Default::default()
                        },
                        sonettobuf::BuffInfo {
                            uid: Some(upd_uid),
                            buff_id: Some(31460002),
                            from_uid: Some(10),
                            duration: Some(2),
                            layer: Some(3),
                            r#type: Some(1),
                            ..Default::default()
                        },
                        sonettobuf::BuffInfo {
                            uid: Some(merge_uid),
                            buff_id: Some(31460002),
                            from_uid: Some(10),
                            duration: Some(3),
                            layer: Some(1),
                            r#type: Some(1),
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
        let changes = managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::Behavior,
                    key: DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: 10,
                target_uid: 10,
                buff_id: 31460002,
                amount: Some(2),
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();

        let observed = EffectPacket::recorded_buff_changes(&changes)
            .into_iter()
            .filter_map(|effect| {
                let kind = effect.effect_type?;
                if kind == EffectType::Buffdel as i32 || kind == EffectType::Buffupdate as i32 {
                    Some((kind, effect.buff.as_ref()?.uid?))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        assert_eq!(observed, expected);
    }
}

#[test]
fn projects_a_semantic_skill_frame_without_reading_runtime_state() {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(20002, "AddExPoint"),
    };
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            skill_id: 20,
            card_index: 0,
            target_uid: Some(-1),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![FrameItem::Change(Box::new(BattleChange::ExPoint(
            ExPointChanges::Value {
                origin,
                change: ExPointApplyResult {
                    spent: false,
                    source_uid: 10,
                    target_uid: 10,
                    kind: ExPointKind::Common,
                    before: 0,
                    requested_delta: 1,
                    applied_delta: 1,
                    after: 1,
                    overflow: 0,
                    cap: 5,
                    effect_type: 0,
                    config_effect: 0,
                },
            },
        )))],
    };

    let steps = project_test(&[frame]).unwrap();

    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].from_id, Some(10));
    assert_eq!(steps[0].to_id, Some(-1));
    assert_eq!(steps[0].act_id, Some(20));
    assert_eq!(steps[0].act_effect[0].effect_num, Some(1));
}

#[test]
fn moxie_transfer_projects_loss_before_gain() {
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(30011, "AbsorbExPoint"),
    };
    let change = |target_uid, before, applied_delta| ExPointApplyResult {
        spent: false,
        source_uid: 10,
        target_uid,
        kind: ExPointKind::Common,
        before,
        requested_delta: applied_delta,
        applied_delta,
        after: before + applied_delta,
        overflow: 0,
        cap: 5,
        effect_type: 0,
        config_effect: 30011,
    };
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            skill_id: 20,
            card_index: 0,
            target_uid: Some(-1),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![FrameItem::Change(Box::new(BattleChange::ExPoint(
            ExPointChanges::Transfer {
                origin,
                loss: change(-1, 2, -1),
                gain: change(10, 0, 1),
            },
        )))],
    };

    let steps = project_test(&[frame]).unwrap();
    let effects = &steps[0].act_effect;
    assert_eq!(effects.len(), 2);
    assert_eq!(
        (effects[0].target_id, effects[0].effect_num),
        (Some(-1), Some(-1))
    );
    assert_eq!(
        (effects[1].target_id, effects[1].effect_num),
        (Some(10), Some(1))
    );
}

#[test]
fn lifecycle_mechanic_projects_as_nested_fake_timeline() {
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: -1,
            skill_id: 20,
            card_index: 0,
            target_uid: Some(-1),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![FrameItem::Child(Box::new(SemanticFrame {
            owner: FrameOwner::LifecycleMechanic,
            trigger: crate::engine::runtime::record::FrameTrigger::Active,
            items: vec![FrameItem::Change(Box::new(BattleChange::ToughnessReset(
                crate::engine::manager::toughness::ToughnessReset {
                    target_uid: -1,
                    before: None,
                    after: None,
                },
            )))],
        }))],
    };

    let steps = project_test(&[frame]).unwrap();
    let nested = steps[0].act_effect[0].fight_step.as_ref().unwrap();

    assert_eq!(steps[0].support_hero_id, None);
    assert_eq!(nested.support_hero_id, None);
    assert_eq!(nested.fake_timeline, Some(true));
    assert_eq!(
        nested.act_effect[0].effect_type,
        Some(EffectType::Toughnessreset as i32)
    );
    assert_eq!(nested.act_effect[0].reserve_str, None);

    let reset_with_after = SemanticFrame {
        owner: FrameOwner::LifecycleMechanic,
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![FrameItem::Change(Box::new(BattleChange::ToughnessReset(
            crate::engine::manager::toughness::ToughnessReset {
                target_uid: -2,
                before: None,
                after: Some(crate::engine::manager::toughness::ToughnessState {
                    value: 1125,
                    point: 6,
                    segment_value: 1125,
                    max_point: 6,
                    team_type: 2,
                    broken: false,
                }),
            },
        )))],
    };
    let steps = project_test(&[reset_with_after]).unwrap();
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(EffectType::Toughnessreset as i32)
    );
    assert_eq!(
        steps[0].act_effect[0].reserve_str.as_deref(),
        Some("6,1125|6,1125|0")
    );
}

#[test]
fn skill_frame_fake_timeline_follows_committed_cue_not_buff_receipt() {
    use crate::engine::{
        manager::{
            BattleManagers,
            buff::{BuffCommand, BuffSpecialCount, SpecialCountPublication},
        },
        runtime::record::RoundCue,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                buffs: vec![BuffInfo {
                    uid: Some(2),
                    from_uid: Some(10),
                    buff_id: Some(31070111),
                    layer: Some(1),
                    act_common_params: Some("1003#1".into()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let receipt = managers
        .execute_buff(BuffCommand::AddSpecialCount(BuffSpecialCount {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60205, "AddBuffAndAddSpecialCount"),
            },
            target_uid: 10,
            marker_ids: vec![31070111],
            count: 1,
            publication: SpecialCountPublication::DecryptionKey,
        }))
        .unwrap();
    assert!(receipt.decryption_key.is_some());

    let skill_frame = |with_cue| SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            skill_id: 31070143,
            card_index: 0,
            target_uid: Some(10),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: if with_cue {
            vec![
                FrameItem::Change(Box::new(BattleChange::Buff(Box::new(receipt.clone())))),
                FrameItem::Cue(RoundCue::FakeTimeline),
            ]
        } else {
            vec![FrameItem::Change(Box::new(BattleChange::Buff(Box::new(
                receipt.clone(),
            ))))]
        },
    };

    let without_cue = project_test(&[skill_frame(false)]).unwrap();
    assert_eq!(without_cue[0].fake_timeline, Some(false));

    let with_cue = project_test(&[skill_frame(true)]).unwrap();
    assert_eq!(with_cue[0].fake_timeline, Some(true));
}

#[test]
fn buff_act_heal_projects_buff_act_id_only_on_v4_0_wire_schema() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(20),
                team_type: Some(1),
                current_hp: Some(50),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let heal = managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Heal(
            crate::engine::manager::hp::HpHeal {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1155, "UltimateMoxieHeal"),
                },
                source_uid: 10,
                target_uid: 20,
                amount: 25,
                config_effect: 0,
                kind: crate::engine::manager::hp::HpHealKind::Normal,
            },
        ))
        .unwrap();
    let frame = SemanticFrame {
        owner: FrameOwner::BuffReward {
            owner_uid: 10,
            buff_id: 31570002,
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![FrameItem::Change(Box::new(BattleChange::Hp(Box::new(
            heal,
        ))))],
    };

    let v3_9 = project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
            schema: crate::engine::fight::versions::FightWireSchema::V3_9,
        },
    )
    .unwrap();
    let v4_0 = project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
            schema: crate::engine::fight::versions::FightWireSchema::V4_0,
        },
    )
    .unwrap();

    assert_eq!(v3_9[0].act_effect[0].buff_act_id, Some(0));
    assert_eq!(v4_0[0].act_effect[0].buff_act_id, Some(1155));
}

#[test]
fn detonated_buff_act_heal_with_config_effect_projects_zero_buff_act_id_on_v4_0_wire_schema() {
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(20),
                team_type: Some(1),
                current_hp: Some(50),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let direct_heal = managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Heal(
            crate::engine::manager::hp::HpHeal {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(849, "AdvancedCure"),
                },
                source_uid: 10,
                target_uid: 20,
                amount: 10,
                config_effect: 0,
                kind: crate::engine::manager::hp::HpHealKind::Normal,
            },
        ))
        .unwrap();
    let detonated_heal = managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Heal(
            crate::engine::manager::hp::HpHeal {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(849, "AdvancedCure"),
                },
                source_uid: 10,
                target_uid: 20,
                amount: 20,
                config_effect: 20009,
                kind: crate::engine::manager::hp::HpHealKind::Normal,
            },
        ))
        .unwrap();
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(20),
            skill_id: 300_901_321,
            card_index: 0,
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![
            FrameItem::Change(Box::new(BattleChange::Hp(Box::new(direct_heal)))),
            FrameItem::Change(Box::new(BattleChange::Hp(Box::new(detonated_heal)))),
        ],
    };

    let v4_0 = project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
            schema: crate::engine::fight::versions::FightWireSchema::V4_0,
        },
    )
    .unwrap();

    assert_eq!(v4_0[0].act_effect[0].config_effect, Some(0));
    assert_eq!(v4_0[0].act_effect[0].buff_act_id, Some(849));
    assert_eq!(v4_0[0].act_effect[1].config_effect, Some(20009));
    assert_eq!(v4_0[0].act_effect[1].buff_act_id, Some(0));
}

#[test]
fn buff_act_damage_hit_leech_projects_zero_buff_act_id_on_v4_0_wire_schema() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(5_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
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
    let damage = managers
        .execute_hp(crate::engine::manager::hp::HpCommand::Damage(
            crate::engine::manager::hp::HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1005, "AttrOnlyCalDamageReplaceAttrADCreator"),
                },
                source_uid: 10,
                target_uid: -1,
                amount: 1_000,
                config_effect: -1,
                effect_kind: crate::engine::manager::hp::DamageEffectKind::Critical,
                typed_attack: None,
                assassinate: false,
                ignore_riposte: false,
                hurt: crate::engine::manager::hp::HurtInfoData {
                    from_uid: 10,
                    is_crit: true,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: crate::engine::manager::hp::HurtDamageFromType::Additional,
                    buff_act_id: 0,
                    buff_uid: 0,
                    hurt_effect_type: EffectType::Additionaldamagecrit as i32,
                    display_amount: None,
                },
                leech: Some(crate::engine::manager::hp::HpLeech {
                    rate: 2_000,
                    efficacy: 1_000,
                    hit_amount: 1_000,
                }),
            },
        ))
        .unwrap();
    let leech = *damage.leech.expect("hit leech committed");
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(-1),
            skill_id: 31200114,
            card_index: 0,
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![FrameItem::Change(Box::new(BattleChange::Hp(Box::new(
            leech,
        ))))],
    };

    let v4_0 = project(
        std::slice::from_ref(&frame),
        WireProfile {
            version: FightVersion::V7,
            absorb: AbsorbHurtMapLayout::ThreeMaps,
            schema: crate::engine::fight::versions::FightWireSchema::V4_0,
        },
    )
    .unwrap();

    assert_eq!(
        v4_0[0].act_effect[0].effect_type,
        Some(EffectType::Bloodlust as i32)
    );
    assert_eq!(v4_0[0].act_effect[0].buff_act_id, Some(0));
}

#[test]
fn move_back_splits_into_sibling_effect_step_and_cluedel_keeps_removed_clues() {
    let clue = crate::engine::manager::clue::ClueEntry {
        uid: 1,
        entity_uid: 10,
        clue_id: 303201,
    };
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            skill_id: 303201212,
            card_index: 1,
            target_uid: Some(-1),
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![
            FrameItem::Change(Box::new(BattleChange::Clue(
                crate::engine::manager::clue::ClueChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60346, "AddClue"),
                    },
                    operations: vec![crate::engine::manager::clue::ClueChange::Added {
                        team_type: 1,
                        position: 1,
                        clues: vec![clue],
                    }],
                },
            ))),
            FrameItem::Change(Box::new(BattleChange::MoveBack(
                crate::engine::manager::entity::position::MoveBackChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60062, "MoveBack"),
                    },
                    target: crate::engine::manager::entity::position::PositionChange {
                        uid: 10,
                        before: 1,
                        after: 2,
                    },
                    displaced: vec![crate::engine::manager::entity::position::PositionChange {
                        uid: 20,
                        before: 2,
                        after: 1,
                    }],
                },
            ))),
            FrameItem::Change(Box::new(BattleChange::Clue(
                crate::engine::manager::clue::ClueChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60349, "DelClueExPoint"),
                    },
                    operations: vec![crate::engine::manager::clue::ClueChange::Removed {
                        team_type: 1,
                        position: 2,
                        clues: vec![clue],
                    }],
                },
            ))),
        ],
    };

    let steps = project_test(&[frame]).unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].act_id, Some(303201212));
    assert_eq!(steps[0].act_effect.len(), 1);
    assert_eq!(steps[1].act_id, Some(0));
    assert_eq!(steps[1].from_id, Some(10));
    assert_eq!(steps[1].act_effect.len(), 2);
    assert_eq!(
        steps[1].act_effect[0].effect_type,
        Some(EffectType::Moveback as i32)
    );
    assert_eq!(
        steps[1].act_effect[1].effect_type,
        Some(EffectType::Cluedel as i32)
    );
    let clues = &steps[1].act_effect[1].clue_position.as_ref().unwrap().clues;
    assert_eq!(clues.len(), 1);
    assert_eq!(clues[0].entity_uid, Some(10));
    assert_eq!(clues[0].clue_id, Some(303201));
}

#[test]
fn move_front_splits_into_source_effect_step_with_zero_config_effect() {
    let clue = crate::engine::manager::clue::ClueEntry {
        uid: 1,
        entity_uid: 10,
        clue_id: 303201,
    };
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: 10,
            target_uid: Some(-4),
            skill_id: 303201122,
            card_index: 3,
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![
            FrameItem::Change(Box::new(BattleChange::Clue(
                crate::engine::manager::clue::ClueChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60346, "AddClue"),
                    },
                    operations: vec![crate::engine::manager::clue::ClueChange::Added {
                        team_type: 1,
                        position: 1,
                        clues: vec![clue],
                    }],
                },
            ))),
            FrameItem::Change(Box::new(BattleChange::MoveFront(
                crate::engine::manager::entity::position::MoveFrontChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60061, "MoveFront"),
                    },
                    target: crate::engine::manager::entity::position::PositionChange {
                        uid: 10,
                        before: 3,
                        after: 2,
                    },
                    displaced: vec![crate::engine::manager::entity::position::PositionChange {
                        uid: 20,
                        before: 2,
                        after: 3,
                    }],
                },
            ))),
        ],
    };

    let steps = project_test(&[frame]).unwrap();
    assert_eq!(steps.len(), 2);
    assert_eq!(steps[0].act_id, Some(303201122));
    assert_eq!(steps[0].act_effect.len(), 1);
    assert_eq!(steps[1].act_id, Some(0));
    assert_eq!(steps[1].from_id, Some(10));
    assert_eq!(steps[1].act_effect.len(), 1);
    let move_front = &steps[1].act_effect[0];
    assert_eq!(move_front.effect_type, Some(EffectType::Movefront as i32));
    assert_eq!(move_front.target_id, Some(10));
    assert_eq!(move_front.effect_num, Some(2));
    assert_eq!(move_front.config_effect, Some(0));
    assert_eq!(move_front.reserve_str.as_deref(), Some("20#3"));
}

#[test]
fn enemy_target_move_front_stays_inline_in_skill_step_with_zero_config_effect() {
    let clue = crate::engine::manager::clue::ClueEntry {
        uid: 1,
        entity_uid: -1,
        clue_id: 1,
    };
    let frame = SemanticFrame {
        owner: FrameOwner::Skill {
            source_uid: -1,
            target_uid: Some(11),
            skill_id: 119_391_046,
            card_index: 1,
        },
        trigger: crate::engine::runtime::record::FrameTrigger::Active,
        items: vec![
            FrameItem::Change(Box::new(BattleChange::Clue(
                crate::engine::manager::clue::ClueChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60346, "AddClue"),
                    },
                    operations: vec![crate::engine::manager::clue::ClueChange::Added {
                        team_type: 2,
                        position: 1,
                        clues: vec![clue],
                    }],
                },
            ))),
            FrameItem::Change(Box::new(BattleChange::MoveFront(
                crate::engine::manager::entity::position::MoveFrontChanges {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60061, "MoveFront"),
                    },
                    target: crate::engine::manager::entity::position::PositionChange {
                        uid: 13,
                        before: 4,
                        after: 2,
                    },
                    displaced: vec![
                        crate::engine::manager::entity::position::PositionChange {
                            uid: 12,
                            before: 3,
                            after: 4,
                        },
                        crate::engine::manager::entity::position::PositionChange {
                            uid: 11,
                            before: 2,
                            after: 3,
                        },
                    ],
                },
            ))),
        ],
    };

    let steps = project_test(&[frame]).unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0].act_id, Some(119_391_046));
    assert_eq!(steps[0].act_effect.len(), 2);
    let move_front = &steps[0].act_effect[1];
    assert_eq!(move_front.effect_type, Some(EffectType::Movefront as i32));
    assert_eq!(move_front.target_id, Some(13));
    assert_eq!(move_front.effect_num, Some(2));
    assert_eq!(move_front.config_effect, Some(0));
    assert_eq!(move_front.reserve_str.as_deref(), Some("12#4|11#3"));
}
