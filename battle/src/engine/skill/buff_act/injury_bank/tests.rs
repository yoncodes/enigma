use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::{
    event::{bus::EventBus, kind::EventKind, subscription::SubscriptionKey},
    manager::buff::BuffGrant,
    runtime::executor::execute_test_rule_op,
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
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
    let pool = TargetPool::from_fight(&fight);
    let subscriber = BuffActSubscriber {
        owner_uid: 10,
        source_uid: 10,
        buff_uid: 20,
        buff_id: 30800141,
        team_type: 1,
        owner_alive: true,
        amount: 1,
        key: SubscriptionKey::new(
            EventKind::HpLost,
            crate::engine::skill::rule::DefinitionKey::new(770, "InjuryBank"),
        ),
        act_type: "InjuryBank".to_owned(),
        effect_time: 0,
        effect_condition: 0,
        args: vec![101, 200, 30800161, 30, 100, 100],
        raw: "770#101#200#30800161#30#100#100".to_owned(),
    };
    let event = BattleEvent::HpLost {
        origin: crate::engine::skill::rule::CommandOrigin {
            domain: crate::engine::skill::rule::RuleDomain::Behavior,
            key: crate::engine::skill::rule::DefinitionKey::new(1, "Damage"),
        },
        source_uid: -1,
        skill_id: 1,
        target_uid: 10,
        amount: 100,
        requested_loss: None,
        damage_from: crate::engine::manager::hp::HurtDamageFromType::Skill,
        buff_uid: None,
    };

    let ops = runtime_rule_ops(&managers, &pool, &subscriber, &event).unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::SetState(BuffSetState {
                params: Some(params),
                ..
            }))),
            RuleOp::BuffFeatureMarker { effect_num: 10, .. },
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                target_uid: 10,
                amount: 100,
                ..
            }))),
            RuleOp::Command(BattleCommand::Hp(HpCommand::Heal(HpHeal {
                target_uid: 11,
                amount: 100,
                ..
            })))
        ] if params == "770#30#200"
    ));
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
