use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use super::*;
use crate::engine::skill::rule::{DefinitionKey, RuleDomain};

fn command() -> ReviveCommand {
    ReviveCommand {
        origin: CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: DefinitionKey::new(1043, "Revive"),
        },
        source_uid: 10,
        target_uid: 10,
        amount: 300,
        buff_uid: 20,
        dispel_statuses: Vec::new(),
        activation_buff_id: None,
    }
}

#[test]
fn only_the_successful_revive_consumes_its_exact_buff() {
    crate::test_support::init_config();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(31250181),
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

    let first = execute(&mut managers, command()).unwrap();
    let second = execute(&mut managers, command()).unwrap();

    assert_eq!(managers.hp.current(10), 300);
    assert!(first.hp.is_some());
    assert!(first.activation.is_none());
    assert!(first.buff_frame.is_none());
    assert_eq!(first.buffs.len(), 1);
    assert_eq!(second, ReviveChanges::default());
}

#[test]
fn activation_revive_records_cure_marker_normal_heal_and_owner_buff_frame() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(0),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![BuffInfo {
                    uid: Some(20),
                    buff_id: Some(22301843),
                    from_uid: Some(10),
                    count: Some(2),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let key = DefinitionKey::new(512, "Cure");
    let changes = execute(
        &mut managers,
        ReviveCommand {
            origin: CommandOrigin {
                domain: RuleDomain::BuffAct,
                key,
            },
            source_uid: 10,
            target_uid: 10,
            amount: 300,
            buff_uid: 20,
            dispel_statuses: Vec::new(),
            activation_buff_id: Some(22301843),
        },
    )
    .unwrap();

    assert_eq!(managers.hp.current(10), 300);
    assert_eq!(
        changes.activation,
        Some(BuffMarkerResult::new(
            10,
            sonettobuf::effect_type_enum::EffectType::Cure as i32,
            22301843,
            512,
        ))
    );
    let hp = changes.hp.unwrap().hp.unwrap();
    assert_eq!(hp.delta, 300);
    assert_eq!(hp.effect_type, 0);
    assert_eq!(hp.config_effect, 0);
    assert_eq!(
        changes.buff_frame,
        Some(ReviveBuffFrame {
            owner_uid: 10,
            source_uid: 10,
            buff_uid: 20,
            buff_id: 22301843,
            key,
        })
    );
    assert_eq!(changes.buffs.len(), 1);
}
