use super::*;

#[test]
fn catalog_contains_every_configured_activity() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let infos = catalog_infos();
    assert_eq!(infos.len(), config::configs::get().activity.len());
    assert!(
        config::configs::get()
            .activity
            .iter()
            .all(|activity| infos.iter().any(|info| info.id == Some(activity.id as u32)))
    );
}

#[test]
fn current_schedule_replaces_the_expired_catalog() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let v4a0_phase1_ms = 1_797_691_800_000;
    assert!(!is_activity_online_at(
        ActivityId::V3a6Dungeon.id(),
        v4a0_phase1_ms
    ));
    assert!(!is_activity_online_at(138502, v4a0_phase1_ms));
    assert!(!is_activity_online_at(138512, v4a0_phase1_ms));
    assert!(!is_activity_online_at(138508, v4a0_phase1_ms));
    assert!(!is_activity_online_at(13801, v4a0_phase1_ms));
    assert!(!is_activity_online_at(13805, v4a0_phase1_ms));
    assert!(!is_activity_online_at(13901, v4a0_phase1_ms));
    assert!(!is_activity_online_at(13905, v4a0_phase1_ms));
    assert!(!is_activity_online_at(13913, v4a0_phase1_ms));
    assert!(!is_activity_online_at(13930, v4a0_phase1_ms));
    assert!(is_activity_online_at(14001, v4a0_phase1_ms));
    assert!(is_activity_online_at(14033, v4a0_phase1_ms));
    assert!(!is_activity_online_at(14228, v4a0_phase1_ms));
    assert!(is_activity_online_at(14228, 1_798_106_400_000));
    assert_eq!(
        catalog_infos_at(v4a0_phase1_ms)
            .iter()
            .filter(|info| info.online == Some(true))
            .count(),
        133
    );
}

#[test]
fn activity101_login_progress_uses_each_active_schedule_window() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let activity_id = 13905;
    let schedule = crate::activity::schedule::get(activity_id).unwrap();
    assert!(!active_act101_activity_ids_at(schedule.start_time - 1).contains(&activity_id));
    assert!(active_act101_activity_ids_at(schedule.start_time).contains(&activity_id));
    assert!(active_act101_activity_ids_at(schedule.end_time).contains(&activity_id));
    assert!(!active_act101_activity_ids_at(schedule.end_time + 1).contains(&activity_id));
    assert!(!active_act101_activity_ids_at(schedule.start_time).contains(&13714));
}

#[test]
fn permanent_end_matches_lua_millisecond_time_shape() {
    assert_eq!(PERMANENT_END_MS, 2_145_934_800_000);
}

#[test]
fn activity_time_uses_copost_version_window() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    assert_eq!(
        version_activity_time_range(),
        Some((1_786_597_200_000, 1_790_225_999_000))
    );
}

#[test]
fn parses_copost_time_with_extra_space() {
    assert_eq!(
        parse_config_time_millis("2026-07-23  4:59:59"),
        Some(1_784_782_799_000)
    );
}

#[test]
fn schedule_preserves_per_activity_windows_and_unlocks() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    assert_eq!(
        activity_time_range(13801),
        (1_790_244_000_000, 1_793_872_799_000)
    );
    assert_eq!(
        activity_time_range(12801),
        (1_786_615_200_000, 2_145_934_800_000)
    );
    assert!(!is_unlocked_by_default(12301));
}

#[test]
fn empty_param_request_keeps_the_catalog_and_current_act125() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let phase1_ms = 1_797_691_800_000;
    let phase2_ms = 1_800_525_600_000;
    assert_eq!(act125_activity_ids_at(phase1_ms), vec![14033]);
    assert_eq!(act125_activity_ids_at(phase2_ms), vec![14042, 14033]);

    let mut infos = catalog_infos_at(phase1_ms);
    apply_act125_activity(&mut infos);

    assert!(infos.iter().any(|info| info.id.is_some()));
    assert!(
        infos
            .iter()
            .any(|info| info.id == Some(14033) && info.online == Some(true))
    );
    assert_eq!(
        infos
            .iter()
            .find(|info| info.id == Some(13907))
            .and_then(|info| info.online),
        Some(false)
    );
    assert_eq!(
        infos
            .iter()
            .find(|info| info.id == Some(13116))
            .and_then(|info| info.online),
        Some(false)
    );
    assert_eq!(
        infos
            .iter()
            .find(|info| info.id == Some(13612))
            .and_then(|info| info.online),
        Some(false)
    );
}

#[test]
fn current_act125_claim_has_material_reward() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let activity_id = act125_activity_ids_at(1_797_691_800_000)[0];
    let row = config::configs::get()
        .activity125
        .iter()
        .find(|row| row.activity_id == activity_id)
        .unwrap();

    assert!(
        !crate::reward::parse(&row.bonus)
            .material_changes()
            .is_empty()
    );
}
