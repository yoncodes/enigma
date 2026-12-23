use super::*;
use crate::engine::fight::versions::{FightVersion, FightWireSchema};

#[test]
fn hero_sp_attribute_wire_fields_follow_the_fight_version() {
    let version6 = base_hero_sp_attribute(FightVersion::V6);
    let version7 = base_hero_sp_attribute(FightVersion::V7);

    assert_eq!(version6.toughness_add, None);
    assert_eq!(version6.play_drop_rate2, None);
    assert_eq!(version7.toughness_add, Some(0));
    assert_eq!(version7.play_drop_rate2, Some(0));
}

#[test]
fn hero_sp_attributes_only_include_living_defenders() {
    crate::test_support::init_config();
    let entity = |uid, current_hp| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(1),
        team_type: Some(2),
        current_hp: Some(current_hp),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![entity(-1, 0), entity(-2, 100)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert_eq!(
        managers
            .hero_sp_attributes(&fight, FightWireSchema::Legacy)
            .into_iter()
            .filter_map(|attribute| attribute.uid)
            .collect::<Vec<_>>(),
        vec![-2]
    );
}

#[test]
fn special_attributes_include_the_active_field() {
    use crate::engine::manager::field::{FieldCommand, FieldDefinition, FieldOperation};

    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-2),
                model_id: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_sp(
        -2,
        &HeroSpAttribute {
            revive: Some(10),
            defense_ignore: Some(20),
            clutch: Some(30),
            ..Default::default()
        },
    );
    let deploy = |field_id, duration| FieldCommand {
        origin: CommandOrigin {
            domain: RuleDomain::Behavior,
            key: DefinitionKey::new(50019, "AddMagicCircle"),
        },
        team: 2,
        operation: FieldOperation::DeployIfAbsent {
            definition: FieldDefinition { field_id, duration },
            create_uid: -2,
            initial_level: 0,
            thresholds: Vec::new(),
        },
    };
    let read = |managers: &BattleManagers| {
        let attributes = managers.hero_sp_attributes(&fight, FightWireSchema::Legacy);
        let attribute = attributes[0].attribute.as_ref().unwrap();
        (attribute.revive, attribute.defense_ignore, attribute.clutch)
    };

    let command = deploy(1261001, 4);
    managers.field.execute_command(command.clone()).unwrap();
    assert_eq!(read(&managers), (Some(210), Some(220), Some(30)));

    managers
        .field
        .execute_command(FieldCommand {
            operation: FieldOperation::Remove,
            ..command
        })
        .unwrap();
    assert_eq!(read(&managers), (Some(10), Some(20), Some(30)));

    managers.field.execute_command(deploy(1251001, 2)).unwrap();
    assert_eq!(read(&managers), (Some(10), Some(20), Some(330)));
}

#[test]
fn hero_sp_attributes_follow_the_fight_version_not_record_mode() {
    crate::test_support::init_config();
    let mut fight = Fight {
        version: Some(7),
        is_record: Some(true),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    assert_eq!(
        managers.hero_sp_attributes(&fight, FightWireSchema::Legacy)[0]
            .attribute
            .as_ref()
            .and_then(|attribute| attribute.device_skill_rate),
        Some(0)
    );
    fight.is_record = Some(false);
    assert_eq!(
        managers.hero_sp_attributes(&fight, FightWireSchema::Legacy)[0]
            .attribute
            .as_ref()
            .and_then(|attribute| attribute.device_skill_rate),
        Some(0)
    );
}

#[test]
fn fight_snapshot_projects_team_lingering_glow_and_crystals() {
    crate::test_support::init_config();
    let mut fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(100),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31340008),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let key = crate::engine::mechanic::lingering_glow::key(1);
    let origin = CommandOrigin {
        domain: RuleDomain::Lifecycle,
        key: DefinitionKey::new(0, "TestLingeringGlow"),
    };
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::Enable { max: Some(750) },
        ))
        .unwrap();
    managers
        .execute_gauge(GaugeCommand::new(
            origin,
            key,
            GaugeOperation::ChangeValue { delta: 121 },
        ))
        .unwrap();
    crate::engine::mechanic::crystal_selection::select(&mut managers, 10, 110).unwrap();

    managers.sync_entities(&mut fight);

    assert_eq!(
        fight.attacker.unwrap().heat_scale,
        Some(sonettobuf::FightHeatScale {
            value: Some(121),
            max: Some(750),
            crystal: Some(110),
        })
    );
}

#[test]
fn hero_sp_attributes_project_active_playmode_immunity_until_removed() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(1),
                    buff_id: Some(116362001),
                    from_uid: Some(-1),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    managers.attribute.override_sp(
        -1,
        &HeroSpAttribute {
            clutch: Some(50),
            normal_skill_rate: Some(50),
            ..Default::default()
        },
    );

    let projected_attribute = |managers: &BattleManagers| {
        managers
            .hero_sp_attributes(&fight, FightWireSchema::Legacy)
            .into_iter()
            .find(|attribute| attribute.uid == Some(-1))
            .and_then(|attribute| attribute.attribute)
    };

    let attribute = projected_attribute(&managers).unwrap();
    assert_eq!(attribute.clutch, Some(50));
    assert_eq!(attribute.normal_skill_rate, Some(50));
    assert_eq!(attribute.play_drop_rate, Some(300));

    managers
        .execute_buff(BuffCommand::Remove(BuffRemove {
            origin: CommandOrigin {
                domain: RuleDomain::Behavior,
                key: DefinitionKey::new(1, "RemoveBuff"),
            },
            target_uid: -1,
            selector: BuffRemoveSelector::ExactId(116362001),
        }))
        .unwrap();

    assert_eq!(
        projected_attribute(&managers).and_then(|attribute| attribute.play_drop_rate),
        Some(0)
    );
}

#[test]
fn hero_sp_attributes_emit_zero_qte_skill_dmg_fields_on_v4_0() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                model_id: Some(1),
                team_type: Some(2),
                current_hp: Some(100),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);

    for schema in [FightWireSchema::Legacy, FightWireSchema::V3_9] {
        let attr = managers.hero_sp_attributes(&fight, schema)[0]
            .attribute
            .clone()
            .unwrap();
        assert_eq!(attr.qte_skill_dmg_add, None);
        assert_eq!(attr.qte_skill_dmg_reduce, None);
    }
    let v4 = managers.hero_sp_attributes(&fight, FightWireSchema::V4_0)[0]
        .attribute
        .clone()
        .unwrap();
    assert_eq!(v4.qte_skill_dmg_add, Some(0));
    assert_eq!(v4.qte_skill_dmg_reduce, Some(0));
}
