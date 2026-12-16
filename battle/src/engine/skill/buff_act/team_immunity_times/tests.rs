use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

use super::*;

#[test]
fn round_start_resets_the_configured_team_control_immunity_budget() {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                current_hp: Some(1),
                buffs: vec![BuffInfo {
                    buff_id: Some(31430144),
                    uid: Some(20),
                    from_uid: Some(10),
                    act_info: vec![BuffActInfo {
                        act_id: Some(1126),
                        param: vec![1],
                        str_param: Some(String::new()),
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let managers = BattleManagers::seeded(&fight);
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| super::super::is_kind(feature, BuffActKind::TeamImmunityTimes))
        .unwrap();

    let ops = setup_rule_ops(&managers, &feature, SetupStage::RoundStart).unwrap();

    assert!(matches!(
        ops.as_slice(),
        [
            RuleOp::Command(BattleCommand::Buff(BuffCommand::SetInternalState(
                BuffSetState {
                    act_info,
                    ..
                }
            ))),
            RuleOp::BuffActInfoMarker(BuffActInfoMarkerResult {
                act_id: 1126,
                params,
                ..
            })
        ] if act_info.as_ref().unwrap()[0].param == [4] && params == &[4]
    ));
}

#[test]
fn prolonging_team_immunity_buff_projects_initial_state_marker_with_reserved_uid() {
    crate::test_support::init_config();
    use crate::engine::{
        manager::buff::BuffGrant,
        packet::effect::EffectPacket,
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };
    use sonettobuf::{HeroAttribute, effect_type_enum::EffectType};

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
    let grant = |buff_id| {
        BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 10,
            target_uid: 10,
            buff_id,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        })
    };

    let first_revelry = managers.execute_buff(grant(31570007)).unwrap();
    let revelry_uid = first_revelry
        .change
        .added
        .as_ref()
        .unwrap()
        .buff
        .uid
        .unwrap();

    let first_immunity = managers.execute_buff(grant(31570009)).unwrap();
    let immunity_uid = first_immunity
        .change
        .added
        .as_ref()
        .unwrap()
        .buff
        .uid
        .unwrap();

    // Prolonging Zero-Proof Revelry (31570007, no initial-state refresh projection) consumes
    // the transient UID and extends duration without emitting BUFFACTINFOUPDATE.
    let prolonged_revelry = managers.execute_buff(grant(31570007)).unwrap();
    assert!(prolonged_revelry.refresh_initial_state_markers.is_empty());
    assert_eq!(prolonged_revelry.change.refreshed.len(), 1);
    assert_eq!(
        prolonged_revelry.change.refreshed[0].after.uid,
        Some(revelry_uid)
    );
    assert_eq!(
        prolonged_revelry.change.refreshed[0].after.duration,
        Some(6)
    );

    // Prolonging 31570009 (1126#4#4) consumes its transient UID and projects BUFFACTINFOUPDATE
    // with that reserveId immediately before BUFFUPDATE on the held UID.
    let prolonged_immunity = managers.execute_buff(grant(31570009)).unwrap();
    assert_eq!(prolonged_immunity.change.refreshed.len(), 1);
    assert_eq!(
        prolonged_immunity.change.refreshed[0].after.uid,
        Some(immunity_uid)
    );
    assert_eq!(
        prolonged_immunity.change.refreshed[0].after.duration,
        Some(6)
    );
    let [marker] = prolonged_immunity.refresh_initial_state_markers.as_slice() else {
        panic!("expected one 1126 refresh initial-state marker");
    };
    assert_eq!(marker.target_uid, 10);
    assert_eq!(marker.act_id, 1126);
    assert_eq!(marker.params, vec![4]);
    let reserved_uid = marker.buff_uid;
    assert!(reserved_uid > immunity_uid);

    let recorded = EffectPacket::recorded_buff_changes(&prolonged_immunity);
    assert_eq!(
        recorded
            .iter()
            .filter_map(|effect| effect.effect_type)
            .collect::<Vec<_>>(),
        vec![
            EffectType::Buffactinfoupdate as i32,
            EffectType::Buffupdate as i32,
        ]
    );
    assert_eq!(recorded[0].reserve_id, Some(reserved_uid));
    assert_eq!(
        recorded[1].buff.as_ref().and_then(|buff| buff.uid),
        Some(immunity_uid)
    );

    let following = managers.execute_buff(grant(101)).unwrap();
    assert!(following.change.added.unwrap().buff.uid.unwrap() > reserved_uid);
}
