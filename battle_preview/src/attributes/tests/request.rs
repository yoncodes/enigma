use super::*;

#[test]
fn opening_metadata_uses_only_its_timeline_window() {
    let directory = test_directory("opening-timeline");
    assert_opening_metadata_window(&directory.join("common"), "20261107_104702_000_");
    assert_opening_metadata_window(&directory.join("common2"), "");
    fs::remove_dir_all(directory).unwrap();
}

fn assert_opening_metadata_window(timeline: &Path, prefix: &str) {
    fs::create_dir(timeline).unwrap();
    let write = |index: usize, command: &str, json: &str| {
        let packet = timeline.join(format!("{prefix}{index:06}_{command}.json"));
        fs::write(&packet, json).unwrap();
        packet
    };
    let request = write(1, "StartDungeonRequest", r#"{"episodeId":100}"#);
    write(2, "StartDungeonRequest", r#"{"episodeId":200}"#);
    let start = write(3, "StartDungeonReply", r#"{"fight":{"episodeId":100}}"#);
    let push = write(4, "CardInfoPush", "{}");
    write(5, "StartDungeonRequest", r#"{"episodeId":200}"#);
    write(6, "EndFightReply", "{}");
    let next = write(7, "StartDungeonReply", r#"{"fight":{"episodeId":200}}"#);
    write(8, "UseClothSkillReply", "{}");
    write(9, "CardInfoPush", "{}");
    write(10, "StartDungeonRequest", r#"{"episodeId":300}"#);
    write(11, "StartDungeonRequest", r#"{"episodeId":300}"#);
    let ambiguous = write(12, "StartDungeonReply", r#"{"fight":{"episodeId":300}}"#);

    assert_eq!(start_request_path(&start).unwrap(), Some(request));
    assert_eq!(opening_card_push_path(&start).unwrap(), Some(push));
    assert_eq!(start_request_path(&next).unwrap(), None);
    assert_eq!(opening_card_push_path(&next).unwrap(), None);
    assert!(
        start_request_path(&ambiguous)
            .unwrap_err()
            .to_string()
            .contains("ambiguous")
    );
}

#[test]
fn captured_derived_attributes_are_not_runtime_inputs() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("derived-poison");
    let hero = hero(uid);
    let fight = fight(uid);
    write_roster(&directory, hero.clone());
    let entity = &fight.attacker.as_ref().unwrap().entitys[0];
    let build = preview_build_input(entity, &hero, None).unwrap();
    let equips = validated_equipment_loadout(entity, &hero, None, None).unwrap();
    let expected = Stats::build_for_loadout(&build, &equips);

    let (ex, sp) = preview_attributes(
        &fight,
        &directory.join("BeginRoundReply_1.json"),
        StartRequestSource::Discover,
    )
    .unwrap();

    assert_eq!(ex, vec![(uid, expected.ex())]);
    assert_eq!(sp, vec![(uid, expected.sp())]);
    assert_ne!(expected.cri, i32::MAX);
    assert_ne!(expected.heal, i32::MAX);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn explicit_request_equipment_overrides_the_roster_default() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("requested-equipment");
    let mut hero = hero(uid);
    hero.default_equip_uid = Some(999);
    write_roster(&directory, hero);
    write_request(
        &directory,
        vec![sonettobuf::FightEquip {
            hero_uid: Some(uid),
            equip_uid: vec![100],
            ..Default::default()
        }],
        false,
    );

    assert!(
        preview_attributes(
            &fight(uid),
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .is_ok()
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn request_and_entity_equipment_mismatch_fails_loudly() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("request-mismatch");
    write_roster(&directory, hero(uid));
    write_request(
        &directory,
        vec![sonettobuf::FightEquip {
            hero_uid: Some(uid),
            equip_uid: vec![999],
            ..Default::default()
        }],
        false,
    );

    assert!(
        preview_attributes(
            &fight(uid),
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .unwrap_err()
        .to_string()
        .contains("invalid equipment metadata")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn request_without_equipment_uses_the_roster_default() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("request-default");
    write_roster(&directory, hero(uid));
    write_request(&directory, Vec::new(), false);

    assert!(
        preview_attributes(
            &fight(uid),
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .is_ok()
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn negative_equipment_metadata_fails_loudly() {
    crate::init_test_config();
    let uid = 42;
    let mut fight = fight(uid);
    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    entity.equips.clear();
    entity.equip_uid = Some(-1);
    let mut hero = hero(uid);
    hero.default_equip_uid = Some(-1);

    assert!(validated_equipment_loadout(entity, &hero, None, None).is_err());
}

#[test]
fn captured_equipment_breakthrough_is_preserved() {
    crate::init_test_config();
    let uid = 42;
    let mut fight = fight(uid);
    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    entity.equips[0].break_lv = Some(3);
    entity.equips[1].break_lv = Some(2);

    let equips = validated_equipment_loadout(entity, &hero(uid), None, None).unwrap();

    assert_eq!(equips[0].break_level, 3);
    assert_eq!(equips[1].break_level, 2);
}

#[test]
fn invalid_captured_equipment_breakthrough_fails_loudly() {
    crate::init_test_config();
    let uid = 42;
    let mut fight = fight(uid);
    fight.attacker.as_mut().unwrap().entitys[0].equips[0].break_lv = Some(4);
    let entity = &fight.attacker.as_ref().unwrap().entitys[0];

    assert!(validated_equipment_loadout(entity, &hero(uid), None, None).is_err());
}

#[test]
fn preview_preserves_explicitly_empty_talent_layout() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("empty-talent-layout");
    let mut hero = hero(uid);
    hero.talent_cube_infos.clear();
    let fight = fight(uid);
    write_roster(&directory, hero.clone());
    let entity = &fight.attacker.as_ref().unwrap().entitys[0];
    let build = preview_build_input(entity, &hero, None).unwrap();
    let equips = validated_equipment_loadout(entity, &hero, None, None).unwrap();
    let captured = Stats::build_for_captured_loadout(&build, &equips);
    let inferred = Stats::build_for_loadout(&build, &equips);

    assert_eq!(
        preview_attributes(
            &fight,
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .unwrap(),
        (vec![(uid, captured.ex())], vec![(uid, captured.sp())]),
    );
    assert_ne!(captured, inferred);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn string_encoded_request_equipment_is_accepted() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("string-request-equipment");
    let mut hero = hero(uid);
    hero.default_equip_uid = Some(999);
    write_roster(&directory, hero);
    fs::write(
        directory.join("StartDungeonRequest.json"),
        serde_json::to_vec(&serde_json::json!({
            "fightGroup": {
                "equips": [{
                    "heroUid": uid.to_string(),
                    "equipUid": ["100"]
                }]
            }
        }))
        .unwrap(),
    )
    .unwrap();

    assert!(
        preview_attributes(
            &fight(uid),
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .is_ok()
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn snake_case_balance_metadata_is_preserved() {
    let directory = test_directory("snake-balance");
    fs::write(
        directory.join("StartDungeonRequest.json"),
        serde_json::to_vec(&serde_json::json!({ "is_balance": true })).unwrap(),
    )
    .unwrap();

    assert!(
        battle_request_metadata(&directory.join("BeginRoundReply_1.json"))
            .unwrap()
            .is_balance
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn activity_request_metadata_unwraps_the_dungeon_request() {
    let directory = test_directory("activity-request");
    fs::write(
        directory.join("StartAct229BattleRequest.json"),
        serde_json::to_vec(&serde_json::json!({
            "startDungeonRequest": {
                "isBalance": true,
                "fightGroup": {
                    "equips": [{ "heroUid": "42", "equipUid": ["100"] }]
                }
            },
            "activityId": 1,
            "stageId": 1
        }))
        .unwrap(),
    )
    .unwrap();

    let metadata = battle_request_metadata(&directory.join("BeginRoundReply_1.json")).unwrap();

    assert!(metadata.is_balance);
    assert_eq!(metadata.selected_equips, HashMap::from([(42, 100)]));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn tower_request_metadata_unwraps_the_dungeon_request_and_assist() {
    let directory = test_directory("tower-request");
    fs::write(
        directory.join("StartTowerBattleRequest.json"),
        serde_json::to_vec(&serde_json::json!({
            "startDungeonRequest": {
                "isBalance": false,
                "fightGroup": {
                    "equips": [{ "heroUid": "262204118", "equipUid": ["492269235"] }],
                    "assistUserId": "400580186",
                    "assistHeroUid": "262204118"
                }
            },
            "type": 1,
            "layerId": 36
        }))
        .unwrap(),
    )
    .unwrap();

    let metadata = battle_request_metadata(&directory.join("StartTowerBattleReply.json")).unwrap();

    assert!(!metadata.is_balance);
    assert_eq!(
        metadata.selected_equips,
        HashMap::from([(262204118, 492269235)])
    );
    let assist = metadata.selected_assist.expect("selected assist");
    assert_eq!(assist.hero_uid, 262204118);
    assert_eq!(assist.user_id, 400580186);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn malformed_activity_request_wrapper_fails_loudly() {
    for (label, request) in [
        ("missing", serde_json::json!({ "activityId": 1 })),
        ("null", serde_json::json!({ "startDungeonRequest": null })),
        (
            "wrong-type",
            serde_json::json!({ "startDungeonRequest": "invalid" }),
        ),
    ] {
        let directory = test_directory(label);
        let path = directory.join("StartAct229BattleRequest.json");
        fs::write(&path, serde_json::to_vec(&request).unwrap()).unwrap();

        assert!(
            request_metadata(&path)
                .unwrap_err()
                .to_string()
                .contains("invalid activity startDungeonRequest")
        );
        fs::remove_dir_all(directory).unwrap();
    }
}

#[test]
fn negative_request_equipment_fails_loudly() {
    let directory = test_directory("negative-request-equipment");
    fs::write(
        directory.join("StartDungeonRequest.json"),
        serde_json::to_vec(&serde_json::json!({
            "fightGroup": {
                "equips": [{ "heroUid": 42, "equipUid": [-1] }]
            }
        }))
        .unwrap(),
    )
    .unwrap();

    assert!(
        battle_request_metadata(&directory.join("BeginRoundReply_1.json"))
            .unwrap_err()
            .to_string()
            .contains("negative equipment uid")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn zero_owner_equipment_rows_are_validated_then_ignored() {
    let directory = test_directory("zero-owner-request");
    fs::write(
        directory.join("StartDungeonRequest.json"),
        serde_json::to_vec(&serde_json::json!({
            "fightGroup": {
                "equips": [
                    { "heroUid": 0, "equipUid": [100] },
                    { "heroUid": 0, "equipUid": [0] },
                    { "heroUid": 42, "equipUid": [200] }
                ]
            }
        }))
        .unwrap(),
    )
    .unwrap();

    assert_eq!(
        battle_request_metadata(&directory.join("BeginRoundReply_1.json"))
            .unwrap()
            .selected_equips,
        HashMap::from([(42, 200)])
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn invalid_zero_owner_equipment_stays_fail_loud() {
    for (label, equip_uid) in [
        ("negative", serde_json::json!([-1])),
        ("malformed", serde_json::json!(["invalid"])),
    ] {
        let directory = test_directory(label);
        fs::write(
            directory.join("StartDungeonRequest.json"),
            serde_json::to_vec(&serde_json::json!({
                "fightGroup": {
                    "equips": [{ "heroUid": 0, "equipUid": equip_uid }]
                }
            }))
            .unwrap(),
        )
        .unwrap();

        assert!(battle_request_metadata(&directory.join("BeginRoundReply_1.json")).is_err());
        fs::remove_dir_all(directory).unwrap();
    }
}

#[test]
fn duplicate_empty_and_selected_request_rows_fail_loudly() {
    let directory = test_directory("mixed-duplicate-request");
    fs::write(
        directory.join("StartDungeonRequest.json"),
        serde_json::to_vec(&serde_json::json!({
            "fightGroup": {
                "equips": [
                    { "heroUid": 42, "equipUid": [] },
                    { "heroUid": 42, "equipUid": [100] }
                ]
            }
        }))
        .unwrap(),
    )
    .unwrap();

    assert!(
        battle_request_metadata(&directory.join("BeginRoundReply_1.json"))
            .unwrap_err()
            .to_string()
            .contains("duplicate equipment selection")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn duplicate_request_equipment_rows_fail_loudly() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("duplicate-request");
    write_roster(&directory, hero(uid));
    let selection = sonettobuf::FightEquip {
        hero_uid: Some(uid),
        equip_uid: vec![100],
        ..Default::default()
    };
    write_request(&directory, vec![selection.clone(), selection], false);

    assert!(
        preview_attributes(
            &fight(uid),
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .unwrap_err()
        .to_string()
        .contains("duplicate equipment selection")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn configured_aid_equipment_requires_one_zero_and_unique_owner() {
    let directory = test_directory("configured-aid-equipment-rows");
    let path = directory.join("StartDungeonRequest.json");
    let write_request = |aid_row| {
        let request = serde_json::json!({
            "fightGroup": {
                "equips": [
                    { "heroUid": "-1", "equipUid": ["0"] },
                    aid_row,
                    { "heroUid": 42, "equipUid": [200] }
                ]
            }
        });
        fs::write(&path, serde_json::to_vec(&request).unwrap()).unwrap();
    };

    write_request(serde_json::json!({ "heroUid": "-2", "equipUid": ["0"] }));
    assert_eq!(
        request_metadata(&path).unwrap().selected_equips,
        HashMap::from([(42, 200)])
    );

    for equipment in [
        serde_json::json!([]),
        serde_json::json!([0, 0]),
        serde_json::json!([200]),
    ] {
        write_request(serde_json::json!({ "heroUid": "-2", "equipUid": equipment }));
        assert!(
            request_metadata(&path)
                .unwrap_err()
                .to_string()
                .contains("invalid hero uid -2")
        );
    }
    write_request(serde_json::json!({ "heroUid": "-2" }));
    assert!(
        request_metadata(&path)
            .unwrap_err()
            .to_string()
            .contains("invalid hero uid -2")
    );

    write_request(serde_json::json!({ "heroUid": "-1", "equipUid": [0] }));
    assert!(
        request_metadata(&path)
            .unwrap_err()
            .to_string()
            .contains("duplicate equipment selection for hero -1")
    );
    fs::remove_dir_all(directory).unwrap();
}
