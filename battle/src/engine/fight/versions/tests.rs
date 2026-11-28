use super::{AbsorbHurtMapLayout, FightVersion};

#[test]
fn reduce_hp_wire_field_is_confirmed_only_for_version_seven() {
    assert!(!FightVersion::V6.writes_reduce_hp());
    assert!(FightVersion::V7.writes_reduce_hp());
}

#[test]
fn legacy_version_round_trips_at_the_wire_boundary() {
    let version = FightVersion::try_from(6).unwrap();
    assert_eq!(version, FightVersion::V6);
    assert_eq!(version.as_i32(), 6);
}

#[test]
fn current_version_round_trips_at_the_wire_boundary() {
    let version = FightVersion::try_from(7).unwrap();
    assert_eq!(version, FightVersion::V7);
    assert_eq!(version.as_i32(), 7);
}

#[test]
fn absent_wire_version_does_not_select_a_profile() {
    assert_eq!(FightVersion::declared(None), None);
    assert_eq!(FightVersion::declared(Some(0)), None);
}

#[test]
fn unsupported_wire_version_is_reported_with_its_value() {
    assert_eq!(FightVersion::declared(Some(8)), None);
    assert_eq!(
        FightVersion::try_from(8).unwrap_err().to_string(),
        "FightVersion(8)"
    );
}

#[test]
fn absorb_hurt_map_layout_follows_the_fight_version() {
    assert_eq!(
        FightVersion::V6.default_absorb_layout(),
        AbsorbHurtMapLayout::TwoMaps
    );
    assert_eq!(
        FightVersion::V7.default_absorb_layout(),
        AbsorbHurtMapLayout::ThreeMaps
    );
}
