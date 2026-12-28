use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

use super::*;
use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffCommand, BuffGrant},
    },
    packet::effect::EffectPacket,
    skill::{
        buff_act::{registry, wire},
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
    },
};

#[test]
fn registers_exact_807_resistances_attr_validation_and_wire_marker() {
    let def =
        registry::find(807, "ResistancesAttr").expect("buff_act 807 ResistancesAttr registered");
    assert_eq!(def.kind, registry::BuffActKind::ResistancesAttr);
    let validator = def.supports.expect("ResistancesAttr arg validator");
    assert!(validator(&[0, 0]));
    assert!(validator(&[403, 1000]));
    assert!(validator(&[411, -9999]));
    assert!(validator(&[501, 500]));
    assert!(!validator(&[403, 0]));
    assert!(!validator(&[102, 500]));
    assert!(!validator(&[0]));

    let wire_def = wire::find(807, "ResistancesAttr").expect("807 wire definition");
    assert_eq!(
        wire_def.markers(wire::WirePhase::Add),
        &[EffectType::Resistancesattr as i32]
    );
    assert_eq!(
        wire_def.markers(wire::WirePhase::Refresh),
        &[EffectType::Resistancesattr as i32]
    );
}

#[test]
fn reads_static_and_dynamic_act_common_params_deltas() {
    let dynamic_buff = BuffInfo {
        buff_id: Some(403),
        act_common_params: Some("807#403#1000".to_owned()),
        ..Default::default()
    };
    assert_eq!(
        attribute_delta(&[807, 0, 0], &dynamic_buff, AttrId::PetrifyResistance),
        1000
    );
    assert_eq!(
        attribute_delta(&[807, 0, 0], &dynamic_buff, AttrId::FreezeResistance),
        0
    );
    assert_eq!(
        attribute_delta(
            &[807, 501, 300],
            &BuffInfo::default(),
            AttrId::ControlResilience
        ),
        300
    );
}

#[test]
fn landing_petrify_grants_control_resilience_buff_and_resists_followup() {
    crate::test_support::init_config();
    // Monster 900041101 (Prison Poet) has controlResilience = 1000, petrified = 0.
    let fight = Fight {
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-3),
                model_id: Some(900041101),
                team_type: Some(2),
                current_hp: Some(100_000),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };

    let changes = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: -2,
            target_uid: -3,
            buff_id: 4021,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    let effects = EffectPacket::recorded_buff_changes(&changes);
    assert_eq!(
        effects
            .iter()
            .filter_map(|e| e.effect_type)
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffadd as i32,
            EffectType::Pertrified as i32,
            EffectType::Buffadd as i32,
            EffectType::Resistancesattr as i32,
        ]
    );
    let resilience_buff = effects[2]
        .buff
        .as_ref()
        .expect("Control Resilience BUFFADD carries BuffInfo");
    assert_eq!(resilience_buff.buff_id, Some(403));
    assert_eq!(resilience_buff.from_uid, Some(-3));
    assert_eq!(resilience_buff.duration, Some(2));
    assert_eq!(
        resilience_buff.act_common_params.as_deref(),
        Some("807#403#1000")
    );
    assert_eq!(managers.buff.buff_resistance(-3, 4021), 1000);
}
