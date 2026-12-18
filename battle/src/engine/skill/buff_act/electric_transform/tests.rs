use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::manager::BattleManagers;

#[test]
fn configured_extra_value_uses_the_carrier_layer() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    buff_id: Some(31430141),
                    uid: Some(2),
                    layer: Some(6),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert_eq!(
        extra_transfers(&managers.buff, &managers.hp, 10),
        vec![ExtraTransfer {
            buff_uid: 2,
            consumed_layers: 6,
            progress: 6,
        }]
    );
}

#[test]
fn transfer_records_include_carrier_and_respect_cap() {
    use crate::engine::{
        manager::buff::{BuffAccumulateActValue, BuffCommand},
        skill::rule::{DefinitionKey, RuleDomain},
    };

    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(31430145),
                        uid: Some(2),
                        from_uid: Some(10),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        buff_id: Some(31430146),
                        uid: Some(3),
                        from_uid: Some(11),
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
    managers
        .execute_buff(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1128, "RecordTeamExElectricTransConsumeValue"),
            },
            target_uid: 10,
            buff_uid: 2,
            act_id: 1128,
            delta: 25,
        }))
        .unwrap();

    let records = transfer_records(&managers.buff, &managers.hp, 1, 10);
    assert_eq!(records.len(), 2);
    assert_eq!(records[0].owner_uid, 10);
    assert_eq!(records[0].delta, 5);
    assert_eq!(records[1].owner_uid, 11);
    assert_eq!(records[1].delta, 10);
}

#[test]
fn recorded_team_damage_bonus_applies_once_through_regular_damage_lane() {
    use crate::engine::{
        damage::{
            AttackPlan,
            handler::{DamageRuntime, resolve_attack_command},
        },
        fight::versions::FightVersion,
        manager::buff::{BuffAccumulateActValue, BuffCommand, BuffGrant},
        manager::hp::{HpCommand, HpDamage},
        skill::{
            rule::{DefinitionKey, RuleDomain},
            target::TargetPool,
        },
    };

    crate::test_support::init_config();
    let entity = |uid, team_type, attack| FightEntityInfo {
        uid: Some(uid),
        level: Some(1),
        team_type: Some(team_type),
        career: Some(1),
        current_hp: Some(1_000),
        attr: Some(sonettobuf::HeroAttribute {
            hp: Some(1_000),
            attack: Some(attack),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut carrier = entity(10, 1, 1_000);
    carrier.buffs.push(BuffInfo {
        buff_id: Some(31430145),
        uid: Some(2),
        from_uid: Some(10),
        ..Default::default()
    });
    let ally = entity(11, 1, 1_000);
    let target = entity(-1, 2, 0);
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![carrier, ally],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![target],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers
        .execute_buff(BuffCommand::AccumulateActValue(BuffAccumulateActValue {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key: DefinitionKey::new(1128, "RecordTeamExElectricTransConsumeValue"),
            },
            target_uid: 10,
            buff_uid: 2,
            act_id: 1128,
            delta: 30,
        }))
        .unwrap();
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "AddBuff"),
            },
            source_uid: 10,
            target_uid: 10,
            buff_id: 31430131,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    for source_uid in [10, 11] {
        assert_eq!(
            managers.buff.attribute_delta(source_uid, AttrId::DmgBonus),
            600
        );
        let runtime = DamageRuntime {
            fight_version: FightVersion::V7,
            pool: &pool,
            attributes: &managers.attribute,
            buffs: &managers.buff,
            target_buffs: &managers.buff,
            hp: &managers.hp,
            fields: None,
            emitter: None,
            team_inspiration: 0,
        };
        let plan = AttackPlan {
            source_uid,
            target_uid: -1,
            skill_id: 31430181,
            rate: 1_000,
            rate_terms: Vec::new(),
            attack_attributes: Vec::new(),
            attack_bonus: 0,
            career_ratio_bonus: 0,
            attack_career: None,
            additional_attack_career: None,
            force_career_restraint: false,
            critical_multiplier_remainder: 0,
            is_conduit: false,
            is_crit: false,
            assassinate: false,
            main_target: true,
            extra_skill_kind: 0,
            performs_extra_action: false,
            additional_enabled: false,
            additional_is_crit: None,
        };
        let resolved = resolve_attack_command(
            &plan,
            runtime,
            CommandOrigin {
                domain: RuleDomain::Skill,
                key: DefinitionKey::new(31430181, "SkillDamage"),
            },
        )
        .unwrap();
        // 1000 * (1000 + 600) / 1000 = 1600 (applied once in regular, not again via attack_local)
        assert!(matches!(
            resolved.command,
            HpCommand::Damage(HpDamage { amount: 1_600, .. })
        ));
    }
}
