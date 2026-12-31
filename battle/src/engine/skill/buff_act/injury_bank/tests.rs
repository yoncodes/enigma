use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::{bus::EventBus, kind::EventKind, subscription::SubscriptionKey},
    manager::buff::BuffGrant,
    runtime::executor::execute_test_rule_op,
    skill::{
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::TargetPool,
    },
};

#[test]
fn injury_bank_grant_publishes_the_initialized_holder_snapshot() {
    use crate::engine::{
        fight::versions::{FightVersion, WireProfile},
        runtime::{determinism::RoundDeterminism, drain},
        skill::{effect::SkillEffectCatalog, target::TargetContext},
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, max_hp, current_hp| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(1),
        attr: Some(HeroAttribute {
            hp: Some(max_hp),
            ..Default::default()
        }),
        current_hp: Some(current_hp),
        ..Default::default()
    };
    for (buff_id, max_hp, capacity) in [(30800141, 17_449, 3_489), (30800143, 20_452, 6_135)] {
        let version = FightVersion::V7;
        let fight = Fight {
            version: Some(version.as_i32()),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        buffs: vec![BuffInfo {
                            uid: Some(50),
                            buff_id: Some(buff_id),
                            from_uid: Some(10),
                            act_common_params: Some("770#77#800".to_owned()),
                            ..Default::default()
                        }],
                        ..entity(10, 4_000, 4_000)
                    },
                    entity(20, max_hp, 10_000),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let origin = CommandOrigin {
            domain: RuleDomain::Behavior,
            key: crate::engine::skill::behavior::registry::ADD_BUFF_KEY,
        };
        let result = drain::run(
            &mut managers,
            &TargetPool::from_fight(&fight),
            &SkillEffectCatalog::default(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(
                BuffGrant {
                    origin,
                    source_uid: 10,
                    target_uid: 20,
                    buff_id,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            )))],
        )
        .unwrap();
        let steps = crate::engine::packet::timeline::project(
            &result.frames,
            WireProfile {
                version,
                absorb: version.default_absorb_layout(),
                schema: Default::default(),
            },
        )
        .unwrap();
        let mut effects = Vec::new();
        crate::test_support::effects(&steps, &mut effects);
        assert!(!effects.iter().any(|effect| {
            effect.target_id == Some(10)
                && effect.effect_type == Some(EffectType::Storageinjury as i32)
        }));
        let published = effects
            .iter()
            .filter_map(|effect| {
                let kind = EffectType::try_from(effect.effect_type?).ok()?;
                (effect.target_id == Some(20)
                    && matches!(
                        kind,
                        EffectType::Buffadd | EffectType::Buffupdate | EffectType::Storageinjury
                    ))
                .then_some((
                    kind,
                    effect
                        .buff
                        .as_ref()
                        .and_then(|buff| buff.act_common_params.as_deref()),
                ))
            })
            .collect::<Vec<_>>();
        let params = format!("770#0#{capacity}");
        assert_eq!(
            published.first(),
            Some(&(EffectType::Buffadd, Some(params.as_str())))
        );
        assert_eq!(
            published,
            [
                (EffectType::Buffadd, Some(params.as_str())),
                (EffectType::Storageinjury, None),
                (EffectType::Storageinjury, Some(params.as_str())),
            ]
        );
        assert_eq!(
            state(&managers, 20),
            Some(InjuryBankState {
                current: 0,
                cap: capacity,
            })
        );
    }
}

#[test]
fn injury_bank_cap_is_a_buff_command_not_private_scanner_state() {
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
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(30800141),
                    from_uid: Some(10),
                    act_common_params: Some("770#0".to_owned()),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30800141,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::BuffAdded,
            crate::engine::skill::rule::DefinitionKey::new(770, "InjuryBank"),
        ),
        act_type: "InjuryBank".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        args: vec![101, 200, 30800161, 30, 100, 100],
        raw: "770#101#200#30800161#30#100#100".to_owned(),
    };
    let output = rule_op(&managers, &subscriber).unwrap();

    execute_test_rule_op(&mut managers, &mut EventBus::default(), output).unwrap();

    assert_eq!(
        managers
            .buff
            .snapshot(10, 20)
            .unwrap()
            .act_common_params
            .as_deref(),
        Some("770#0#200")
    );
}

#[test]
fn stored_injury_crossing_a_threshold_heals_each_living_ally() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(800),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30800141),
                        from_uid: Some(10),
                        act_common_params: Some("770#20#200".to_owned()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(500),
                    attr: Some(HeroAttribute {
                        hp: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let gain = damage::plan(&managers, 10, 100).unwrap().unwrap();
    assert!(matches!(
        gain.update,
        BuffCommand::SetStateSnapshot(BuffSetState { params: Some(params), .. })
            if params == "770#30#200"
    ));
    assert_eq!(
        gain.heals
            .iter()
            .map(|heal| (heal.target_uid, heal.amount, heal.config_effect, heal.kind))
            .collect::<Vec<_>>(),
        [
            (
                10,
                100,
                0,
                crate::engine::manager::hp::HpHealKind::InjuryBank
            ),
            (
                11,
                100,
                0,
                crate::engine::manager::hp::HpHealKind::InjuryBank
            ),
        ]
    );
}

#[test]
fn stored_injury_snapshot_projects_single_storage_effect_modified_heal_and_triggers_healed_passive()
{
    use crate::engine::{
        fight::versions::{FightVersion, FightWireSchema, WireProfile},
        manager::hp::{DamageEffectKind, HpCommand, HpDamage, HurtDamageFromType, HurtInfoData},
        runtime::{determinism::RoundDeterminism, drain},
        skill::{effect::SkillEffectCatalog, target::TargetContext},
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let entity = |uid, team_type, current_hp, passive_skill, buffs| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![
                entity(
                    10,
                    1,
                    800,
                    vec![30800161],
                    vec![
                        BuffInfo {
                            uid: Some(20),
                            buff_id: Some(30800141),
                            from_uid: Some(10),
                            act_common_params: Some("770#20#200".to_owned()),
                            ..Default::default()
                        },
                        BuffInfo {
                            uid: Some(21),
                            buff_id: Some(70021),
                            from_uid: Some(10),
                            ..Default::default()
                        },
                    ],
                ),
                entity(
                    11,
                    1,
                    500,
                    Vec::new(),
                    vec![BuffInfo {
                        uid: Some(22),
                        buff_id: Some(70021),
                        from_uid: Some(11),
                        ..Default::default()
                    }],
                ),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 2, 1_000, Vec::new(), Vec::new())],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(crate::test_support::game_data(), &fight);
    let result = drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
            HpDamage {
                origin: CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(1, "SkillDamage"),
                },
                source_uid: -1,
                target_uid: 10,
                amount: 100,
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
        )))],
    )
    .unwrap();

    for (schema, expected_buff_act_id) in [
        (FightWireSchema::V4_0, Some(770)),
        (FightWireSchema::V3_9, Some(0)),
    ] {
        let steps = crate::engine::packet::timeline::project(
            &result.frames,
            WireProfile {
                version: FightVersion::V7,
                absorb: FightVersion::V7.default_absorb_layout(),
                schema,
            },
        )
        .unwrap();
        let mut effects = Vec::new();
        crate::test_support::effects(&steps, &mut effects);

        assert!(!effects.iter().any(|effect| {
            effect.target_id == Some(10)
                && effect.effect_type == Some(EffectType::Buffupdate as i32)
        }));
        let storage: Vec<_> = effects
            .iter()
            .filter(|effect| effect.effect_type == Some(EffectType::Storageinjury as i32))
            .collect();
        assert_eq!(storage.len(), 1);
        assert_eq!(storage[0].effect_num, Some(30));
        assert_eq!(
            storage[0]
                .buff
                .as_ref()
                .and_then(|buff| buff.act_common_params.as_deref()),
            Some("770#30#200")
        );

        let bank_heals: Vec<_> = effects
            .iter()
            .filter(|effect| effect.effect_type == Some(EffectType::Injurybankheal as i32))
            .map(|effect| {
                (
                    effect.target_id,
                    effect.effect_num,
                    effect.config_effect,
                    effect.buff_act_id,
                )
            })
            .collect();
        // Base 10% of 1000 = 100; Nasty Wound (70021, 601#500) halves healing taken to 50.
        assert_eq!(
            bank_heals,
            [
                (Some(10), Some(50), Some(0), expected_buff_act_id),
                (Some(11), Some(50), Some(0), expected_buff_act_id),
            ]
        );
    }

    // Condition 591 (NoneMode::Healed) on 30800161 must trigger from INJURYBANKHEAL and deal
    // Genesis DMG (behavior 60052) to defender -1.
    assert!(managers.hp.current(-1) < 1_000);
}

#[test]
fn solace_snapshots_empathy_as_flat_attack_on_grant() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(1_000),
                    attr: Some(HeroAttribute {
                        attack: Some(1_200),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    current_hp: Some(1_000),
                    buffs: vec![BuffInfo {
                        uid: Some(20),
                        buff_id: Some(30800141),
                        from_uid: Some(11),
                        act_common_params: Some("770#174#3489".to_owned()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    assert_eq!(managers.origin_attribute(10, AttrId::Attack), 1_200);
    let added = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(60039, "RealDamageSelfAndAddBuffToTarget"),
            },
            source_uid: 11,
            target_uid: 10,
            buff_id: 30800111,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap()
        .change
        .added
        .unwrap();

    assert_eq!(added.buff.act_common_params.as_deref(), Some("767#317"));
    assert_eq!(managers.origin_attribute(10, AttrId::Attack), 1_517);
}

#[test]
fn injury_logback_settles_on_buffs_settled_and_declares_add_marker() {
    use crate::engine::{
        event::{kind::EventKind, payload::BattleEvent},
        manager::{buff::BuffRemoveSelector, hp::HurtDamageFromType},
        skill::{
            buff_act::wire::{WirePhase, find as find_wire},
            subscriber::active_buffs_for_owners,
        },
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(10_000),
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
                current_hp: Some(100_000),
                attr: Some(HeroAttribute {
                    hp: Some(100_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let added = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: -1,
            buff_id: 30800121,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap()
        .change
        .added
        .unwrap();
    let buff_uid = added.buff.uid.unwrap();

    let wire = find_wire(768, "InjuryLogback").unwrap();
    assert_eq!(
        wire.markers(WirePhase::Add),
        &[EffectType::Injurylogback as i32]
    );

    let subscribers = active_buffs_for_owners(&managers, EventKind::RoundEndFinalSettlement, &[-1]);
    let subscriber = subscribers
        .iter()
        .find(|sub| sub.buff_uid == buff_uid && sub.key.definition.opcode == 768)
        .expect("768 InjuryLogback should subscribe to RoundEndFinalSettlement");

    let record_ops = logback_rule_ops(
        &managers,
        subscriber,
        &BattleEvent::HpLost {
            origin: CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(30800131, "Skill"),
            },
            source_uid: 10,
            target_uid: -1,
            amount: 10_000,
            requested_loss: Some(10_000),
            skill_id: 30800131,
            buff_uid: None,
            damage_from: HurtDamageFromType::Skill,
        },
    )
    .unwrap();
    assert_eq!(record_ops.len(), 1);
    let RuleOp::Command(BattleCommand::Buff(cmd)) = record_ops.into_iter().next().unwrap().op
    else {
        panic!("expected AccumulateActValue buff command");
    };
    managers.execute_buff(cmd).unwrap();

    let settle_ops = logback_rule_ops(
        &managers,
        subscriber,
        &BattleEvent::BuffsSettled(Vec::new()),
    )
    .unwrap();
    assert_eq!(settle_ops.len(), 2);
    assert!(settle_ops[0].group_with_siblings);
    assert!(matches!(
        &settle_ops[0].op,
        RuleOp::Command(BattleCommand::Hp(HpCommand::Lose(loss)))
            if loss.target_uid == -1 && loss.amount == 3_000
    ));
    assert!(!settle_ops[1].group_with_siblings);
    assert!(matches!(
        &settle_ops[1].op,
        RuleOp::Command(BattleCommand::Buff(BuffCommand::RemoveAfterTrigger(remove)))
            if remove.target_uid == -1 && remove.selector == BuffRemoveSelector::Uid(buff_uid)
    ));
}
