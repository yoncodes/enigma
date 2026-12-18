use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::engine::{
    manager::buff::{BuffCommand, BuffGrant, BuffRemove, BuffRemoveSelector},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};
use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute, HeroExAttribute};

fn managers(source_attack: i32, source_hp: i32, source_critical_dmg: i32) -> BattleManagers {
    crate::test_support::init_config();
    let mut managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(source_hp),
                    attr: Some(HeroAttribute {
                        hp: Some(source_hp),
                        attack: Some(source_attack),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(2_000),
                    attr: Some(HeroAttribute {
                        hp: Some(2_000),
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    managers.attribute.override_ex(
        10,
        &HeroExAttribute {
            cri_dmg: Some(source_critical_dmg),
            ..Default::default()
        },
    );
    managers.attribute.override_ex(
        11,
        &HeroExAttribute {
            cri_dmg: Some(1_500),
            ..Default::default()
        },
    );
    managers
}

#[test]
fn supports_only_proven_capped_attribute_shapes() {
    assert!(supports(&[AttrId::Attack.id(), 80, 250]));
    assert!(supports(&[AttrId::Hp.id(), 100, 1_550]));
    assert!(supports(&[AttrId::CriticalDmg.id(), 200, 480]));
    assert!(!supports(&[AttrId::Attack.id(), 80]));
    assert!(!supports(&[AttrId::DmgBonus.id(), 80, 250]));
}

fn grant(managers: &mut BattleManagers, buff_id: i32) -> BattleEvent {
    let changes = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            source_uid: 10,
            target_uid: 11,
            buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let added = changes.change.added.as_ref().expect("buff added");
    assert_eq!(
        added
            .buff
            .act_info
            .iter()
            .filter_map(|info| info.str_param.as_deref())
            .collect::<Vec<_>>(),
        if buff_id == 31460131 {
            vec!["102#250", "101#1250"]
        } else {
            vec!["102#310", "101#1550"]
        }
    );
    assert_eq!(
        added
            .pre_markers
            .iter()
            .map(|marker| (marker.target_uid, marker.str_param.as_deref()))
            .collect::<Vec<_>>(),
        added
            .buff
            .act_info
            .iter()
            .map(|info| (0, info.str_param.as_deref()))
            .collect::<Vec<_>>()
    );
    assert!(changes.leading_pre_markers);
    changes
        .events()
        .into_iter()
        .find(|event| matches!(event, BattleEvent::BuffAdded(_)))
        .unwrap()
}

#[test]
fn snapshots_source_relative_values_and_caps() {
    let mut managers = managers(4_000, 20_000, 2_000);
    let event = grant(&mut managers, 31460131);
    let ops = transaction_rule_ops(&managers, &event);
    assert!(
        !ops.iter()
            .any(|(_, op)| matches!(op, RuleOp::BuffActInfoMarker(_)))
    );
    assert!(ops.iter().any(|(_, op)| matches!(
        op,
        RuleOp::Command(BattleCommand::Hp(HpCommand::GrantBorrowedMax { adjustment, .. }))
            if adjustment.delta == 1_250
    )));
    assert_eq!(managers.origin_attribute(11, AttrId::Attack), 1_250);
}

#[test]
fn source_relative_grant_leads_with_target_zero_snapshot_markers() {
    let mut managers = managers(4_000, 20_000, 2_000);
    let act_info = definition_snapshot(&managers, 31460131, 10).unwrap();
    let changes = managers
        .execute_buff(BuffCommand::GrantSourceRelative(
            crate::engine::manager::buff::SourceRelativeBuffGrant {
                grant: BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::BuffAct,
                        key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
                    },
                    source_uid: 10,
                    target_uid: 11,
                    buff_id: 31460131,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
                act_info: act_info.clone(),
                relation: None,
            },
        ))
        .unwrap();
    let added = changes.change.added.as_ref().expect("buff added");
    assert_eq!(
        added
            .pre_markers
            .iter()
            .map(|marker| (marker.target_uid, marker.str_param.clone()))
            .collect::<Vec<_>>(),
        act_info
            .iter()
            .map(|info| (0, info.str_param.clone()))
            .collect::<Vec<_>>()
    );
    assert!(changes.leading_pre_markers);
}

#[test]
fn critical_damage_snapshot_is_capped_and_lasts_until_removal() {
    for (source_critical_dmg, expected) in [(2_000, 400), (4_000, 480)] {
        let mut managers = managers(4_000, 20_000, source_critical_dmg);
        managers.buff.add(&managers.hp, 10, 11, 203, 0);
        let changes = managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
                },
                source_uid: 10,
                target_uid: 11,
                buff_id: 31440111,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
        let expected_str = format!("203#{expected}");
        assert!(
            changes
                .change
                .added
                .as_ref()
                .expect("buff added")
                .buff
                .act_info
                .iter()
                .any(|info| {
                    info.act_id == Some(1131)
                        && info.str_param.as_deref() == Some(expected_str.as_str())
                })
        );
        let added = changes
            .events()
            .into_iter()
            .find(|event| matches!(event, BattleEvent::BuffAdded(_)))
            .unwrap();
        let BattleEvent::BuffAdded(change) = &added else {
            unreachable!()
        };
        let buff_uid = change.buff_uid;
        assert!(
            changes
                .change
                .added
                .as_ref()
                .expect("buff added")
                .pre_markers
                .iter()
                .any(|marker| marker.target_uid == 0
                    && marker.str_param.as_deref() == Some(expected_str.as_str()))
        );
        assert!(
            !transaction_rule_ops(&managers, &added)
                .iter()
                .any(|(_, op)| matches!(op, RuleOp::BuffActInfoMarker(_)))
        );
        assert_eq!(
            managers.origin_attribute(11, AttrId::CriticalDmg),
            1_650 + expected
        );
        assert_eq!(
            crate::engine::damage::handler::crit_damage_multiplier(
                11,
                10,
                &crate::engine::skill::target::TargetPool::default(),
                &managers,
            ),
            1_650 + expected
        );
        let damage_pool = crate::engine::skill::target::TargetPool::from_fight(&Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(2_000),
                    attr: Some(HeroAttribute {
                        attack: Some(1_000),
                        ..Default::default()
                    }),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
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
        let critical_damage = |managers: &BattleManagers| {
            let command = crate::engine::damage::handler::resolve_attack_command(
                &crate::engine::damage::AttackPlan {
                    source_uid: 11,
                    target_uid: 10,
                    skill_id: 1,
                    rate: 1_000,
                    rate_terms: Vec::new(),
                    attack_bonus: 0,
                    attack_attributes: Vec::new(),
                    career_ratio_bonus: 0,
                    attack_career: None,
                    additional_attack_career: None,
                    force_career_restraint: false,
                    critical_multiplier_remainder: 0,
                    is_conduit: false,
                    is_crit: true,
                    assassinate: false,
                    main_target: true,
                    extra_skill_kind: 0,
                    performs_extra_action: false,
                    additional_enabled: false,
                    additional_is_crit: None,
                },
                crate::engine::damage::handler::DamageRuntime {
                    fight_version: FightVersion::V7,
                    pool: &damage_pool,
                    attributes: &managers.attribute,
                    buffs: &managers.buff,
                    target_buffs: &managers.buff,
                    hp: &managers.hp,
                    fields: None,
                    emitter: Some(&managers.emitter),
                    team_inspiration: 0,
                },
                CommandOrigin {
                    domain: RuleDomain::Skill,
                    key: DefinitionKey::new(1, "SkillDamage"),
                },
            )
            .map(|resolved| resolved.command)
            .unwrap();
            let HpCommand::Damage(damage) = command else {
                unreachable!()
            };
            damage.amount
        };
        let snapshotted_damage = critical_damage(&managers);
        managers.attribute.override_ex(
            10,
            &HeroExAttribute {
                cri_dmg: Some(9_000),
                ..Default::default()
            },
        );
        assert_eq!(
            managers.origin_attribute(11, AttrId::CriticalDmg),
            1_650 + expected
        );
        assert_eq!(critical_damage(&managers), snapshotted_damage);

        managers
            .execute_buff(BuffCommand::Remove(BuffRemove {
                origin: CommandOrigin {
                    domain: RuleDomain::BuffAct,
                    key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
                },
                target_uid: 11,
                selector: BuffRemoveSelector::Uid(buff_uid),
            }))
            .unwrap();
        assert_eq!(managers.origin_attribute(11, AttrId::CriticalDmg), 1_650);
        assert_eq!(snapshotted_damage - critical_damage(&managers), expected);
        assert_eq!(
            crate::engine::damage::handler::crit_damage_multiplier(
                11,
                10,
                &crate::engine::skill::target::TargetPool::default(),
                &managers,
            ),
            1_650
        );
    }
}

#[test]
fn enhanced_caps_and_removal_use_the_snapshot() {
    let mut managers = managers(4_000, 20_000, 2_000);
    let added = grant(&mut managers, 31460139);
    let BattleEvent::BuffAdded(change) = added else {
        unreachable!()
    };
    let removal = managers
        .execute_buff(BuffCommand::Remove(BuffRemove {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            target_uid: 11,
            selector: BuffRemoveSelector::Uid(change.buff_uid),
        }))
        .unwrap();
    let removed = removal
        .events()
        .into_iter()
        .find(|event| matches!(event, BattleEvent::BuffRemoved(_)))
        .unwrap();
    assert!(matches!(
        removed,
        BattleEvent::BuffRemoved(change) if change.act_value == 1_550
    ));
    let ops = transaction_rule_ops(&managers, &removed);
    assert!(ops.iter().any(|(_, op)| matches!(
        op,
        RuleOp::Command(BattleCommand::Hp(HpCommand::AdjustMax(change)))
            if change.delta == -1_550
    )));
}

#[test]
fn one_way_snapshot_excludes_existing_one_way_fixed_attribute_bonuses() {
    crate::test_support::init_config();
    let mut managers = BattleManagers::seeded(&Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(2_450),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(HeroAttribute {
                        hp: Some(10_000),
                        attack: Some(2_144),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    });
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            source_uid: 10,
            target_uid: 11,
            buff_id: 31460134,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    assert_eq!(managers.origin_attribute(11, AttrId::Attack), 2_340);

    let act_info = definition_snapshot(&managers, 306601011, 11).unwrap();
    assert_eq!(
        act_info
            .iter()
            .filter_map(|info| info.str_param.as_deref())
            .collect::<Vec<_>>(),
        vec!["102#428"]
    );
}

#[test]
fn removing_non_hp_one_way_buff_emits_zero_delta_max_hp_change_after_publish() {
    use crate::engine::{
        event::{bus::EventBus, subscription::PublicationPhase},
        runtime::executor::execute_test_rule_op,
        skill::buff_act,
    };
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    assert_eq!(
        buff_act::registry::expiry_publication(
            &[1131, AttrId::Attack.id(), 200, 500],
            "EachChangeAttrOneWay",
            buff_act::effect_time::ROUND_START_DURATION,
        ),
        Some(PublicationPhase::AfterPublish)
    );

    let mut managers = managers(2_400, 10_536, 2_000);
    let granted = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            source_uid: 10,
            target_uid: 11,
            buff_id: 306601011,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let buff_uid = granted.change.added.as_ref().unwrap().buff.uid.unwrap();

    let removal = managers
        .execute_buff(BuffCommand::Remove(BuffRemove {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            target_uid: 11,
            selector: BuffRemoveSelector::Uid(buff_uid),
        }))
        .unwrap();
    let removed = removal
        .events()
        .into_iter()
        .find(|event| matches!(event, BattleEvent::BuffRemoved(_)))
        .unwrap();

    let ops = transaction_rule_ops(&managers, &removed);
    assert_eq!(ops.len(), 1);
    assert!(matches!(
        &ops[0].1,
        RuleOp::Command(BattleCommand::Hp(HpCommand::RemoveReplacedMax(adjust)))
            if adjust.target_uid == 11 && adjust.delta == 0
    ));
    let (feature, op) = ops.into_iter().next().unwrap();
    assert_eq!(
        buff_act::transaction_publication(&feature, &op, &removed, &managers),
        Some(PublicationPhase::BeforePublish)
    );

    let mut bus = EventBus::default();
    let outcome = execute_test_rule_op(&mut managers, &mut bus, op).unwrap();
    assert_eq!(
        (managers.hp.current(11), managers.hp.max(11)),
        (2_000, 2_000)
    );
    let changes = outcome.changes();
    assert_eq!(changes.len(), 1);
    let effects = crate::engine::packet::timeline::project_change_for_test(&changes[0]).unwrap();
    assert_eq!(effects.len(), 1);
    assert_eq!(effects[0].effect_type, Some(EffectType::Maxhpchange as i32));
    assert_eq!(effects[0].target_id, Some(11));
    assert_eq!(effects[0].buff_act_id, Some(1131));
    assert_eq!(effects[0].effect_num, Some(2_000));

    let crit_granted = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            source_uid: 10,
            target_uid: 11,
            buff_id: 31440116,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();
    let crit_uid = crit_granted
        .change
        .added
        .as_ref()
        .unwrap()
        .buff
        .uid
        .unwrap();
    let crit_removed = managers
        .execute_buff(BuffCommand::Remove(BuffRemove {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1131, "EachChangeAttrOneWay"),
            },
            target_uid: 11,
            selector: BuffRemoveSelector::Uid(crit_uid),
        }))
        .unwrap()
        .events()
        .into_iter()
        .find(|event| matches!(event, BattleEvent::BuffRemoved(_)))
        .unwrap();
    assert!(transaction_rule_ops(&managers, &crit_removed).is_empty());
}
