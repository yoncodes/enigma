use sonettobuf::{
    BuffActInfo, BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute,
    fight_hurt_info::ImmunityFromType,
};

use crate::engine::{
    fight::versions::{FightVersion, FightWireSchema, WireProfile},
    manager::{
        BattleManagers,
        hp::{
            DamageEffectKind, DamageImmunity, HpChanges, HpCommand, HpCommandError, HpDamage,
            HurtDamageFromType, HurtInfoData,
        },
    },
    packet::timeline,
    runtime::{
        change::BattleChange,
        record::{FrameOwner, FrameTrigger, push_change, push_root},
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

#[test]
fn ripple_negates_smaller_hits_and_breaks_on_an_equal_hit() {
    crate::test_support::init_config();
    let unit = |uid, team| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    buff_id: Some(31572001),
                    from_uid: Some(10),
                    act_info: vec![BuffActInfo {
                        act_id: Some(1153),
                        param: vec![800],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..unit(10, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let hit = |target_uid, amount| {
        HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(0, "TestIncomingAttack"),
            },
            source_uid: -1,
            target_uid,
            amount,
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
                hurt_effect_type: sonettobuf::effect_type_enum::EffectType::Damage as i32,
                display_amount: None,
            },
            leech: None,
        })
    };

    let small = managers.execute_rule_hp(hit(10, 799)).unwrap();
    assert_eq!(small.changes.applied_damage(), 0);
    assert_eq!(
        small.changes.damage_immunity,
        Some(DamageImmunity::RippleBalance)
    );
    let immunity_field = |changes: &HpChanges, schema| {
        let mut frames = Vec::new();
        let frame = push_root(&mut frames, FrameOwner::Command, FrameTrigger::Active);
        push_change(
            &mut frames,
            &frame,
            BattleChange::Hp(Box::new(changes.clone())),
        );
        let steps = timeline::project(
            &frames,
            WireProfile {
                version: FightVersion::V7,
                schema,
                ..Default::default()
            },
        )
        .unwrap();
        steps[0].act_effect[0]
            .hurt_info
            .as_ref()
            .unwrap()
            .immunity_from_type
    };
    assert_eq!(
        immunity_field(&small.changes, FightWireSchema::Legacy),
        None
    );
    assert_eq!(
        immunity_field(&small.changes, FightWireSchema::V3_9),
        Some(ImmunityFromType::Narcissus as i32)
    );
    assert_eq!(managers.hp.current(10), 10_000);
    assert!(small.before_hp_markers.is_empty());
    assert_eq!(
        managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [800]
    );

    let mut shielded = managers.clone();
    shielded.hp.add_shield(10, 30, 30);
    let shielded_immune = shielded.execute_rule_hp(hit(10, 799)).unwrap();
    assert!(shielded_immune.changes.hp.is_none());
    assert_eq!(shielded.hp.current(10), 10_000);
    assert_eq!(shielded.hp.shield(10), 30);
    assert_eq!(
        shielded.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [800]
    );

    let shielded_break = shielded.execute_rule_hp(hit(10, 800)).unwrap();
    assert_eq!(shielded_break.before_hp_markers.len(), 1);
    assert_eq!(shielded_break.changes.hp.unwrap().delta, -530);
    assert_eq!(shielded.hp.current(10), 9_470);
    assert_eq!(shielded.hp.shield(10), 0);
    assert!(shielded.buff.snapshot(10, 100).is_none());

    assert!(
        managers
            .execute_rule_hp_batch(vec![hit(10, 800), hit(10, -1)])
            .is_err()
    );
    assert_eq!(managers.hp.current(10), 10_000);
    assert_eq!(
        managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [800]
    );

    let batch = managers
        .execute_rule_hp_batch(vec![hit(10, 800), hit(10, 800)])
        .unwrap();
    let [equal, next] = batch.as_slice() else {
        panic!("expected both staged hits");
    };
    assert_eq!(equal.before_hp_markers[0].params, [0]);
    assert_eq!(equal.changes.applied_damage(), 560);
    assert_eq!(equal.changes.damage_immunity, None);
    assert_eq!(
        immunity_field(&equal.changes, FightWireSchema::V3_9),
        Some(ImmunityFromType::None as i32)
    );
    assert_eq!(next.changes.applied_damage(), 800);
    assert_eq!(managers.hp.current(10), 8_640);
    let removed = equal.changes.post_damage_expiry.as_ref().unwrap();
    assert_eq!(removed.change.removed[0].buff.act_info[0].param, [0]);
    assert!(managers.buff.snapshot(10, 100).is_none());

    {
        use crate::engine::{
            event::payload::BattleEvent,
            runtime::{determinism::RoundDeterminism, drain},
            skill::{
                action::{SkillInvocation, SkillRequest, SkillTarget},
                effect::SkillEffectCatalog,
                target::{TargetContext, TargetPool},
            },
        };

        let mut fight = fight.clone();
        let enemy = &mut fight.defender.as_mut().unwrap().entitys[0];
        enemy.model_id = Some(3006);
        enemy.attr.as_mut().unwrap().attack = Some(1_000);
        let attack = 30060111;
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [attack], []);
        let mut managers = BattleManagers::seeded(&fight);
        let result = drain::run_action(
            drain::BattleAccess::new(
                &mut managers,
                &TargetPool::from_fight(&fight),
                &catalog,
                &mut RoundDeterminism::default(),
                TargetContext::default(),
            ),
            [],
            None,
            SkillInvocation {
                target: SkillTarget::Explicit(10),
                ..SkillRequest {
                    source_uid: -1,
                    skill_id: attack,
                }
                .into()
            },
        )
        .unwrap();
        let hit = result.events.iter().position(|event| {
            matches!(event, BattleEvent::Hit(hit) if hit.skill_id == attack && hit.target_uid == 10)
        });
        let expiry = result.events.iter().position(
            |event| matches!(event, BattleEvent::BuffRemoved(change) if change.buff_uid == 100),
        );
        assert!(matches!((hit, expiry), (Some(hit), Some(expiry)) if hit < expiry));
    }

    let mut shielded = fight;
    shielded
        .attacker
        .as_mut()
        .unwrap()
        .entitys
        .push(FightEntityInfo {
            buffs: vec![BuffInfo {
                uid: Some(101),
                buff_id: Some(31430144),
                from_uid: Some(11),
                act_info: vec![BuffActInfo {
                    act_id: Some(1125),
                    param: vec![100],
                    str_param: Some(String::new()),
                }],
                ..Default::default()
            }],
            ..unit(11, 1)
        });
    let mut managers = BattleManagers::seeded(&shielded);
    let batch = managers
        .execute_rule_hp_batch(vec![hit(11, 800), hit(10, 800)])
        .unwrap();
    let [shield_hit, ripple_hit] = batch.as_slice() else {
        panic!("expected both staged hits");
    };
    assert_eq!(
        shield_hit
            .changes
            .team_shared_shield_absorbed
            .unwrap()
            .after,
        0
    );
    assert!(ripple_hit.changes.team_shared_shield_absorbed.is_none());
    assert_eq!(ripple_hit.changes.applied_damage(), 560);
    assert!(managers.buff.snapshot(10, 100).is_none());
}

#[test]
fn ripple_mitigates_buff_genesis_dot_with_parent_reset_marker() {
    crate::test_support::init_config();
    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent},
        manager::hp::HpLoss,
        runtime::drain,
        skill::{
            effect::SkillEffectCatalog,
            target::{TargetContext, TargetPool},
        },
    };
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
                buffs: vec![
                    BuffInfo {
                        uid: Some(100),
                        buff_id: Some(31570001),
                        from_uid: Some(20),
                        act_info: vec![BuffActInfo {
                            act_id: Some(1153),
                            param: vec![453],
                            ..Default::default()
                        }],
                        ..Default::default()
                    },
                    BuffInfo {
                        uid: Some(101),
                        buff_id: Some(420404),
                        from_uid: Some(-1),
                        duration: Some(2),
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

    let dot_loss = |amount| {
        HpCommand::Lose(HpLoss {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(202, "Dot"),
            },
            source_uid: -1,
            target_uid: 10,
            amount,
            config_effect: 0,
            hurt: Some(HurtInfoData {
                from_uid: -1,
                is_crit: false,
                career_restraint: false,
                reduce_hp: 0,
                effect_id: 0,
                skill_id: 0,
                damage_from: HurtDamageFromType::Buff,
                buff_act_id: 202,
                buff_uid: 101,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: Some(amount),
            }),
        })
    };

    // Negated below Ripple balance: 0 damage, no HpLost event, Ripple stays intact.
    let mut managers = BattleManagers::seeded(&fight);
    let negated = managers.execute_rule_hp(dot_loss(452)).unwrap();
    assert_eq!(negated.changes.applied_damage(), 0);
    assert_eq!(managers.hp.current(10), 10_000);
    assert_eq!(
        negated.changes.damage_immunity,
        Some(DamageImmunity::RippleBalance)
    );
    assert!(negated.changes.hp.is_none());
    assert_eq!(negated.changes.damage.unwrap().amount, 0);
    assert!(
        negated
            .changes
            .events()
            .iter()
            .all(|event| !matches!(event, BattleEvent::HpLost { .. }))
    );
    assert_eq!(
        managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [453]
    );
    let mut negated_frames = Vec::new();
    let frame = push_root(
        &mut negated_frames,
        FrameOwner::Command,
        FrameTrigger::Active,
    );
    push_change(
        &mut negated_frames,
        &frame,
        BattleChange::Hp(Box::new(negated.changes.clone())),
    );
    let steps = timeline::project(
        &negated_frames,
        WireProfile {
            version: FightVersion::V7,
            schema: FightWireSchema::V3_9,
            ..Default::default()
        },
    )
    .unwrap();
    let hurt = steps[0].act_effect[0].hurt_info.as_ref().unwrap();
    assert_eq!(
        steps[0].act_effect[0].effect_type,
        Some(EffectType::Origindamage as i32)
    );
    assert_eq!(steps[0].act_effect[0].buff_act_id, Some(202));
    assert_eq!(steps[0].act_effect[0].effect_num, Some(0));
    assert_eq!(hurt.damage, Some(0));
    assert_eq!(hurt.reduce_hp, Some(0));
    assert_eq!(
        hurt.immunity_from_type,
        Some(ImmunityFromType::Narcissus as i32)
    );

    // Break at 1873 (>= 453) deals 1312, removes Ripple in inner frame, and emits reset marker in parent frame.
    let mut managers = BattleManagers::seeded(&fight);
    let broken = managers.execute_rule_hp(dot_loss(1873)).unwrap();
    assert_eq!(broken.changes.applied_damage(), 1312);
    assert!(broken.before_hp_markers.is_empty());
    assert_eq!(broken.parent_after_hp_markers.len(), 1);
    assert_eq!(broken.parent_after_hp_markers[0].act_id, 1153);
    assert_eq!(broken.parent_after_hp_markers[0].params, [0]);
    assert_eq!(
        broken.changes.hp.unwrap().hurt.unwrap().display_amount,
        Some(1312)
    );
    let removed = broken.changes.post_damage_expiry.as_ref().unwrap();
    assert_eq!(removed.change.removed[0].buff.buff_id, Some(31570001));
    assert_eq!(removed.change.removed[0].buff.act_info[0].param, [0]);

    // End-to-end RoundEnd Dot tick + timeline projection places BUFFACTINFOUPDATE directly after the 420404 FightStep.
    let mut corrode_fight = fight.clone();
    corrode_fight.attacker.as_mut().unwrap().entitys[0].current_hp = Some(12_488);
    corrode_fight.attacker.as_mut().unwrap().entitys[0]
        .attr
        .as_mut()
        .unwrap()
        .hp = Some(12_488);
    corrode_fight.defender.as_mut().unwrap().entitys[0].current_hp = Some(100_000);
    corrode_fight.defender.as_mut().unwrap().entitys[0]
        .attr
        .as_mut()
        .unwrap()
        .hp = Some(100_000);
    let mut managers = BattleManagers::seeded(&corrode_fight);
    let pool = TargetPool::from_fight(&corrode_fight);
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut determinism = crate::engine::runtime::determinism::RoundDeterminism::default();
    let drained = drain::run_group_event(
        drain::BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut determinism,
            TargetContext::default(),
        ),
        BattleEvent::Kind(EventKind::RoundEnd),
        drain::ReactionLane::BuffActs,
        Some(&[10]),
    )
    .unwrap();
    let projected = timeline::project(
        &drained.frames,
        WireProfile {
            version: FightVersion::V7,
            schema: FightWireSchema::V3_9,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(projected.len(), 1);
    let outer = &projected[0].act_effect;
    let fight_step = outer[0].fight_step.as_ref().unwrap();
    assert_eq!(fight_step.act_id, Some(420404));
    assert_eq!(
        fight_step
            .act_effect
            .iter()
            .map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            Some(EffectType::Dot as i32),
            Some(EffectType::Origindamage as i32),
            Some(EffectType::Buffdel as i32),
        ]
    );
    assert_eq!(fight_step.act_effect[1].effect_num, Some(1312));
    assert_eq!(
        fight_step.act_effect[2].buff.as_ref().unwrap().buff_id,
        Some(31570001)
    );
    assert_eq!(
        outer[1].effect_type,
        Some(EffectType::Buffactinfoupdate as i32)
    );
    assert_eq!(outer[1].reserve_id, Some(100));
    assert_eq!(
        outer[1].buff_act_info.as_ref().unwrap().param.as_slice(),
        &[0]
    );
}

#[test]
fn ripple_ignores_non_buff_hp_loss_and_rejects_lock_hp_conflict() {
    crate::test_support::init_config();
    use crate::engine::manager::hp::HpLoss;
    use sonettobuf::effect_type_enum::EffectType;

    let mut fight = Fight {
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
                        param: vec![800],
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

    // Plain HpCommand::Lose without Buff Origindamage/Origincrit hurt is not mitigated.
    let mut managers = BattleManagers::seeded(&fight);
    let plain_loss = managers
        .execute_rule_hp(HpCommand::Lose(HpLoss {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(0, "TestLoss"),
            },
            source_uid: 10,
            target_uid: 10,
            amount: 500,
            config_effect: 0,
            hurt: None,
        }))
        .unwrap();
    assert_eq!(plain_loss.changes.applied_damage(), 500);
    assert_eq!(managers.hp.current(10), 9_500);
    assert!(managers.buff.snapshot(10, 100).is_some());

    // Unproven Buff Origindamage HpCommand::Lose producers (RealDamageKill, ReboundBasedOnDamage)
    // must remain unmitigated by Ripple rather than inheriting Dot behavior.
    for (opcode, type_name, display_amount) in [
        (1028, "RealDamageKill", 9999),
        (743, "ReboundBasedOnDamage", 500),
    ] {
        let hp_before = managers.hp.current(10);
        let outcome = managers
            .execute_rule_hp(HpCommand::Lose(HpLoss {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(opcode, type_name),
                },
                source_uid: 20,
                target_uid: 10,
                amount: 500,
                config_effect: 0,
                hurt: Some(HurtInfoData {
                    from_uid: 20,
                    is_crit: false,
                    career_restraint: false,
                    reduce_hp: 0,
                    effect_id: 0,
                    skill_id: 0,
                    damage_from: HurtDamageFromType::Buff,
                    buff_act_id: opcode,
                    buff_uid: 103,
                    hurt_effect_type: EffectType::Origindamage as i32,
                    display_amount: Some(display_amount),
                }),
            }))
            .unwrap();
        assert_eq!(outcome.changes.applied_damage(), 500);
        assert!(outcome.changes.damage_immunity.is_none());
        assert_eq!(managers.hp.current(10), hp_before - 500);
        assert_eq!(
            managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
            [800]
        );
    }

    // Co-occurring LockHp capping below the incoming Buff Origindamage hit returns UnsupportedRippleInteraction.
    fight.attacker.as_mut().unwrap().entitys[0]
        .buffs
        .push(BuffInfo {
            uid: Some(102),
            buff_id: Some(9290251),
            from_uid: Some(10),
            ..Default::default()
        });
    let mut managers = BattleManagers::seeded(&fight);
    let result = managers.execute_rule_hp(HpCommand::Lose(HpLoss {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(202, "Dot"),
        },
        source_uid: -1,
        target_uid: 10,
        amount: 5_000,
        config_effect: 0,
        hurt: Some(HurtInfoData {
            from_uid: -1,
            is_crit: false,
            career_restraint: false,
            reduce_hp: 0,
            effect_id: 0,
            skill_id: 0,
            damage_from: HurtDamageFromType::Buff,
            buff_act_id: 202,
            buff_uid: 101,
            hurt_effect_type: EffectType::Origindamage as i32,
            display_amount: Some(5_000),
        }),
    }));
    assert!(matches!(
        result,
        Err(HpCommandError::UnsupportedRippleInteraction(10))
    ));
    assert_eq!(managers.hp.current(10), 10_000);
    assert_eq!(
        managers.buff.snapshot(10, 100).unwrap().act_info[0].param,
        [800]
    );
}

#[test]
fn ripple_balance_mitigates_dot_no_limit_origin_damage_tick() {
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
    let dot_no_limit_damage = |amount| {
        HpCommand::Damage(HpDamage {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(721, "DotNoLimit"),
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
                buff_act_id: 721,
                buff_uid: 1173,
                hurt_effect_type: EffectType::Origindamage as i32,
                display_amount: Some(amount),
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

    // Below threshold (387 < 453): negated to 0 with Narcissus immunity and Ripple preserved.
    let mut managers = BattleManagers::seeded(&fight);
    let mitigated = managers.execute_rule_hp(dot_no_limit_damage(387)).unwrap();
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
    assert_eq!(effect.buff_act_id, Some(721));
    assert_eq!(effect.effect_num, Some(0));
    assert_eq!(hurt.damage, Some(0));
    assert_eq!(hurt.reduce_hp, Some(0));
    assert_eq!(
        hurt.immunity_from_type,
        Some(ImmunityFromType::Narcissus as i32)
    );

    // Break-through (>= 453): 1873 reduced by 30% to 1312, updating display_amount and removing Ripple.
    let mut managers = BattleManagers::seeded(&fight);
    let broken = managers.execute_rule_hp(dot_no_limit_damage(1873)).unwrap();
    assert_eq!(broken.changes.applied_damage(), 1312);
    assert_eq!(managers.hp.current(10), 10_000 - 1312);
    assert!(managers.buff.snapshot(10, 100).is_none());
    let steps = project(&broken.changes);
    let effect = &steps[0].act_effect[0];
    let hurt = effect.hurt_info.as_ref().unwrap();
    assert_eq!(effect.effect_type, Some(EffectType::Origindamage as i32));
    assert_eq!(effect.buff_act_id, Some(721));
    assert_eq!(effect.effect_num, Some(1312));
    assert_eq!(hurt.damage, Some(1312));
    assert_eq!(hurt.reduce_hp, Some(-1312));
}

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
            ..Default::default()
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
    assert!(immune.changes.leech.is_none());
    assert_eq!(managers.hp.current(10), 1_000);

    // 2. Fully shielded hit emits no leech.
    let fully_shielded = managers.execute_rule_hp(damage_cmd(-2, 600)).unwrap();
    assert!(fully_shielded.changes.leech.is_none());
    assert_eq!(managers.hp.current(10), 1_000);

    // 3. Partially shielded hit (400 shield left vs 1000 damage -> 600 post-shield) leeches from 600 -> 300.
    let partially_shielded = managers.execute_rule_hp(damage_cmd(-2, 1_000)).unwrap();
    assert_eq!(
        partially_shielded
            .changes
            .leech
            .as_ref()
            .and_then(|leech| leech.hp)
            .map(|hp| hp.delta),
        Some(300)
    );
    assert_eq!(managers.hp.current(10), 1_300);

    // 4. Unshielded overkill (2000 vs 200 HP) leeches from full 2000 -> 1000.
    let overkill = managers.execute_rule_hp(damage_cmd(-3, 2_000)).unwrap();
    assert_eq!(
        overkill
            .changes
            .leech
            .as_ref()
            .and_then(|leech| leech.hp)
            .map(|hp| hp.delta),
        Some(1_000)
    );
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
