use super::*;

#[test]
fn numeric_timeline_pairs_a_start_and_submitted_rounds() {
    let files = [
        "000101_StartDungeonRequest.json",
        "000102_StartDungeonReply.json",
        "000105_AutoRoundRequest.json",
        "000106_AutoRoundReply.json",
        "000107_BeginRoundRequest.json",
        "000108_BeginRoundReply.json",
        "000114_BeginRoundRequest.json",
        "000115_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);
    let [battle] = battles.as_slice() else {
        panic!("expected exactly one battle");
    };
    assert_eq!(battle.start, files[1]);
    assert_eq!(battle.start_request.as_ref(), Some(&files[0]));
    let [first, second] = battle.rounds.as_slice() else {
        panic!("expected two rounds");
    };
    assert_eq!(first.request, files[4]);
    assert_eq!(first.reply, files[5]);
    assert!(first.directly_submitted(&first.autos[0]));
    assert_eq!(second.request, files[6]);
    assert_eq!(second.reply, files[7]);
}

#[test]
fn session_timeline_splits_battles_and_assigns_cloth_to_the_next_round() {
    let files = [
        "20260927_080404_694_000408_StartDungeonRequest.json",
        "20260927_080404_757_000410_StartDungeonReply.json",
        "20260927_080409_543_000415_UseClothSkillRequest.json",
        "20260927_080411_302_000420_BeginRoundRequest.json",
        "20260927_080411_371_000421_BeginRoundReply.json",
        "20260927_080415_000_000422_UseClothSkillRequest.json",
        "20260927_080420_569_000424_BeginRoundRequest.json",
        "20260927_080420_623_000425_BeginRoundReply.json",
        "20260927_080425_182_000460_EndFightPush.json",
        "20260927_080430_000_000470_GetServerTimeReply.json",
        "20260927_080433_212_000474_StartDungeonReply.json",
        "20260927_080439_544_000485_BeginRoundRequest.json",
        "20260927_080439_611_000486_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);

    assert_eq!(battles.len(), 2);
    let first = &battles[0];
    assert_eq!(first.start, files[1]);
    assert_eq!(first.start_request.as_ref(), Some(&files[0]));
    assert_eq!(
        first.rounds,
        vec![
            CapturedRound {
                index: 1,
                request: files[3].clone(),
                reply: files[4].clone(),
                autos: Vec::new(),
                cloth: vec![CapturedCloth {
                    request: files[2].clone(),
                    reply: None,
                }],
                ..Default::default()
            },
            CapturedRound {
                index: 2,
                request: files[6].clone(),
                reply: files[7].clone(),
                autos: Vec::new(),
                cloth: vec![CapturedCloth {
                    request: files[5].clone(),
                    reply: None,
                }],
                ..Default::default()
            },
        ]
    );
    assert_eq!(battles[1].start, files[10]);
    assert_eq!(battles[1].start_request, None);
    assert_eq!(battles[1].rounds.len(), 1);
}

#[test]
fn session_timeline_pairs_a_cloth_reply_with_its_request() {
    let files = [
        "20260927_080404_757_000410_StartDungeonReply.json",
        "20260927_080409_543_000415_UseClothSkillRequest.json",
        "20260927_080409_600_000416_UseClothSkillReply.json",
        "20260927_080411_302_000420_BeginRoundRequest.json",
        "20260927_080411_371_000421_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);

    assert_eq!(battles[0].rounds[0].cloth.len(), 1);
    assert_eq!(battles[0].rounds[0].cloth[0].request, files[1]);
    assert_eq!(
        battles[0].rounds[0].cloth[0].reply.as_ref(),
        Some(&files[2])
    );
}

#[test]
fn session_timeline_preserves_trailing_cloth_without_following_round() {
    let files = [
        "20261130_080404_757_000410_StartTowerBattleReply.json",
        "20261130_080409_543_000415_UseClothSkillRequest.json",
        "20261130_080409_600_000416_UseClothSkillReply.json",
        "20261130_080411_302_000420_BeginRoundRequest.json",
        "20261130_080411_371_000421_BeginRoundReply.json",
        "20261130_080415_000_000422_UseClothSkillRequest.json",
        "20261130_080415_050_000423_UseClothSkillReply.json",
        "20261130_080420_000_000424_EndFightPush.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);

    assert_eq!(battles.len(), 1);
    assert_eq!(battles[0].rounds.len(), 1);
    assert_eq!(
        battles[0].trailing_cloth,
        vec![CapturedCloth {
            request: files[5].clone(),
            reply: Some(files[6].clone()),
        }]
    );
}

#[test]
fn session_timeline_pairs_auto_planning_with_the_following_round() {
    let files = [
        "20261011_110256_429_002589_StartDungeonReply.json",
        "20261011_110305_582_002594_AutoRoundRequest.json",
        "20261011_110305_631_002595_AutoRoundReply.json",
        "20261011_110308_819_002596_BeginRoundRequest.json",
        "20261011_110308_964_002597_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);

    assert_eq!(
        battles[0].rounds[0].autos,
        vec![CapturedAuto {
            request: files[1].clone(),
            reply: files[2].clone(),
            after_cloth: 0,
        }]
    );
}

#[test]
fn only_the_auto_directly_submitted_after_cloth_supplies_an_observed_aim() {
    let files = [
        "20261011_110256_429_002589_StartDungeonReply.json",
        "20261011_110305_582_002590_AutoRoundRequest.json",
        "20261011_110305_631_002591_AutoRoundReply.json",
        "20261011_110306_631_002592_UseClothSkillRequest.json",
        "20261011_110306_632_002593_UseClothSkillReply.json",
        "20261011_110307_612_002594_AutoRoundRequest.json",
        "20261011_110307_653_002595_AutoRoundReply.json",
        "20261011_110308_819_002596_BeginRoundRequest.json",
        "20261011_110308_964_002597_BeginRoundReply.json",
    ]
    .map(PathBuf::from);
    let battles = split_session(&files);
    let round = &battles[0].rounds[0];
    assert!(!round.directly_submitted(&round.autos[0]));
    assert!(round.directly_submitted(&round.autos[1]));
}

#[test]
fn session_timeline_keeps_auto_plans_on_each_side_of_cloth_use() {
    let files = [
        "20261011_110000_000_000001_StartDungeonReply.json",
        "20261011_110001_000_000002_AutoRoundRequest.json",
        "20261011_110002_000_000003_AutoRoundReply.json",
        "20261011_110003_000_000004_UseClothSkillRequest.json",
        "20261011_110004_000_000005_UseClothSkillReply.json",
        "20261011_110005_000_000006_AutoRoundRequest.json",
        "20261011_110006_000_000007_AutoRoundReply.json",
        "20261011_110007_000_000008_BeginRoundRequest.json",
        "20261011_110008_000_000009_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);
    let round = &battles[0].rounds[0];

    assert_eq!(round.autos.len(), 2);
    assert_eq!(round.autos[0].request, files[1]);
    assert_eq!(round.autos[0].reply, files[2]);
    assert_eq!(round.autos[0].after_cloth, 0);
    assert_eq!(round.autos[1].request, files[5]);
    assert_eq!(round.autos[1].reply, files[6]);
    assert_eq!(round.autos[1].after_cloth, 1);
}

#[test]
fn session_timeline_positions_auto_plan_when_its_request_arrives() {
    let files = [
        "20261011_110000_000_000001_StartDungeonReply.json",
        "20261011_110001_000_000002_AutoRoundRequest.json",
        "20261011_110002_000_000003_UseClothSkillRequest.json",
        "20261011_110003_000_000004_UseClothSkillReply.json",
        "20261011_110004_000_000005_AutoRoundReply.json",
        "20261011_110005_000_000006_BeginRoundRequest.json",
        "20261011_110006_000_000007_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);
    let auto = &battles[0].rounds[0].autos[0];

    assert_eq!(auto.request, files[1]);
    assert_eq!(auto.reply, files[4]);
    assert_eq!(auto.after_cloth, 0);
}

#[test]
fn session_timeline_does_not_carry_incomplete_auto_input_across_rounds() {
    let files = [
        "20261011_110000_000_000001_StartDungeonReply.json",
        "20261011_110001_000_000002_AutoRoundRequest.json",
        "20261011_110002_000_000003_BeginRoundRequest.json",
        "20261011_110003_000_000004_BeginRoundReply.json",
        "20261011_110004_000_000005_AutoRoundReply.json",
        "20261011_110005_000_000006_BeginRoundRequest.json",
        "20261011_110006_000_000007_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);

    assert_eq!(battles[0].rounds.len(), 2);
    assert!(battles[0].rounds[0].autos.is_empty());
    assert!(battles[0].rounds[1].autos.is_empty());
}

#[test]
fn fixed_folder_pairs_timestamped_cloth_packets_by_order() {
    let directory =
        std::env::temp_dir().join(format!("enigma-cloth-pairing-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    for name in [
        "UseClothSkillRequest_8_20261011_123156_212.json",
        "UseClothSkillReply_8_20261011_123156_277.json",
        "UseClothSkillRequest_8_20261011_123157_839.json",
        "UseClothSkillReply_8_20261011_123157_907.json",
    ] {
        fs::write(directory.join(name), "{}").unwrap();
    }

    let inputs = cloth_inputs(&directory, 8).unwrap();

    assert_eq!(inputs.len(), 2);
    assert_eq!(
        inputs[0].reply.as_deref().and_then(Path::file_name),
        Some(std::ffi::OsStr::new(
            "UseClothSkillReply_8_20261011_123156_277.json"
        ))
    );
    assert_eq!(
        inputs[1].reply.as_deref().and_then(Path::file_name),
        Some(std::ffi::OsStr::new(
            "UseClothSkillReply_8_20261011_123157_907.json"
        ))
    );

    fs::remove_file(directory.join("UseClothSkillReply_8_20261011_123157_907.json")).unwrap();
    assert_eq!(
        cloth_inputs(&directory, 8).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    fs::write(
        directory.join("UseClothSkillReply_8_20261011_123157_907.json"),
        "{}",
    )
    .unwrap();
    fs::write(
        directory.join("UseClothSkillReply_8_20261011_123159_548.json"),
        "{}",
    )
    .unwrap();
    assert_eq!(
        cloth_inputs(&directory, 8).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn fixed_folder_recovers_cloth_request_from_common_capture() {
    let root = std::env::temp_dir().join(format!(
        "enigma-common-cloth-pairing-{}",
        std::process::id()
    ));
    let battle = root.join("decoded/FocusedFlashback/Battle1");
    let common = root.join("decoded/common");
    fs::create_dir_all(&battle).unwrap();
    fs::create_dir_all(&common).unwrap();
    let request = common.join("20261104_140111_560_000235_UseClothSkillRequest.json");
    fs::write(&request, r#"{"type":9}"#).unwrap();
    fs::write(
        common.join("20261104_140111_694_000236_UseClothSkillReply.json"),
        r#"{"round":{"curRound":3}}"#,
    )
    .unwrap();
    let reply = battle.join("UseClothSkillReply_3.json");
    fs::write(&reply, r#"{"round":{"curRound":3}}"#).unwrap();

    assert_eq!(
        cloth_inputs(&battle, 3).unwrap(),
        vec![CapturedCloth {
            request,
            reply: Some(reply),
        }]
    );

    fs::write(
        common.join("20261104_140112_560_000237_UseClothSkillRequest.json"),
        r#"{"type":8}"#,
    )
    .unwrap();
    fs::write(
        common.join("20261104_140112_694_000238_UseClothSkillReply.json"),
        r#"{"round":{"curRound":3}}"#,
    )
    .unwrap();
    assert_eq!(
        cloth_inputs(&battle, 3).unwrap_err().kind(),
        io::ErrorKind::InvalidData
    );

    fs::remove_dir_all(root).unwrap();
}

#[test]
fn activity_timeline_pairs_the_wrapped_start_request_and_reply() {
    let files = [
        "20260927_080404_694_000408_StartAct229BattleRequest.json",
        "20260927_080404_757_000410_StartAct229BattleReply.json",
        "20260927_080411_302_000420_BeginRoundRequest.json",
        "20260927_080411_371_000421_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);

    assert_eq!(battles.len(), 1);
    assert_eq!(battles[0].start, files[1]);
    assert_eq!(battles[0].start_request.as_ref(), Some(&files[0]));
    assert_eq!(battles[0].rounds.len(), 1);
}

#[test]
fn groups_timestamped_replies_by_battle_and_orders_selected_rounds() {
    let directory = std::env::temp_dir().join(format!(
        "enigma-session-reply-selection-{}",
        std::process::id()
    ));
    fs::create_dir_all(&directory).unwrap();
    for name in [
        "20260927_080404_757_000410_StartDungeonReply.json",
        "20260927_080411_302_000420_BeginRoundRequest.json",
        "20260927_080411_371_000421_BeginRoundReply.json",
        "20260927_080420_569_000424_BeginRoundRequest.json",
        "20260927_080420_623_000425_BeginRoundReply.json",
        "20260927_080421_757_000426_StartDungeonReply.json",
        "20260927_080422_302_000427_BeginRoundRequest.json",
        "20260927_080423_371_000428_BeginRoundReply.json",
    ] {
        fs::write(directory.join(name), "{}").unwrap();
    }
    let first = directory.join("20260927_080411_371_000421_BeginRoundReply.json");
    let second = directory.join("20260927_080420_623_000425_BeginRoundReply.json");
    let other = directory.join("20260927_080423_371_000428_BeginRoundReply.json");
    let alias = directory.join("..").join(directory.file_name().unwrap());
    let second_alias = alias.join(second.file_name().unwrap());
    let selected = [second.clone(), other.clone(), first.clone(), second_alias];

    let battles = CapturedBattle::from_session_replies(&selected).unwrap();

    assert_eq!(battles.len(), 2);
    assert_eq!(battles[0].battle.rounds.len(), 2);
    assert_eq!(battles[0].replies[0], (1, first));
    assert_eq!(battles[0].replies.len(), 2);
    assert_eq!(battles[0].replies[1].0, 2);
    assert_eq!(
        fs::canonicalize(&battles[0].replies[1].1).unwrap(),
        fs::canonicalize(second).unwrap()
    );
    assert_eq!(battles[1].battle.rounds.len(), 1);
    assert_eq!(battles[1].replies, [(1, other)]);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn session_timeline_pairs_qte_phases_with_cloth_offset() {
    let files = [
        "000101_StartDungeonReply.json",
        "000102_EnterQTERoundRequest.json",
        "000103_EnterQTERoundReply.json",
        "000104_UseQTESkillRequest.json",
        "000105_UseQTESkillReply.json",
        "000106_UseClothSkillRequest.json",
        "000107_UseClothSkillReply.json",
        "000108_EnterQTERoundRequest.json",
        "000109_EnterQTERoundReply.json",
        "000110_UseQTESkillRequest.json",
        "000111_UseQTESkillReply.json",
        "000112_UseQTESkillRequest.json",
        "000113_UseQTESkillReply.json",
        "000114_BeginRoundRequest.json",
        "000115_BeginRoundReply.json",
    ]
    .map(PathBuf::from);

    let battles = split_session(&files);
    let [battle] = battles.as_slice() else {
        panic!("expected exactly one battle");
    };
    let [round] = battle.rounds.as_slice() else {
        panic!("expected one round");
    };
    assert_eq!(round.cloth.len(), 1);
    assert_eq!(
        round.qtes,
        vec![
            CapturedQte {
                enter_request: files[1].clone(),
                enter_reply: Some(files[2].clone()),
                skills: vec![CapturedQteSkill {
                    request: files[3].clone(),
                    reply: Some(files[4].clone()),
                }],
                after_cloth: 0,
            },
            CapturedQte {
                enter_request: files[7].clone(),
                enter_reply: Some(files[8].clone()),
                skills: vec![
                    CapturedQteSkill {
                        request: files[9].clone(),
                        reply: Some(files[10].clone()),
                    },
                    CapturedQteSkill {
                        request: files[11].clone(),
                        reply: Some(files[12].clone()),
                    },
                ],
                after_cloth: 1,
            },
        ]
    );
}

#[test]
fn fixed_folder_recovers_qte_phases_from_common_capture() {
    let root =
        std::env::temp_dir().join(format!("enigma-common-qte-pairing-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let battle = root.join("decoded/Dungeon/Battle1");
    let common = root.join("decoded/common");
    fs::create_dir_all(&battle).unwrap();
    fs::create_dir_all(&common).unwrap();

    fs::write(
        battle.join("StartDungeonReply.json"),
        r#"{"round":{"curRound":1}}"#,
    )
    .unwrap();
    fs::write(battle.join("BeginRoundRequest_1.json"), r#"{"opers":[]}"#).unwrap();
    let round_reply = battle.join("BeginRoundReply_1.json");
    fs::write(&round_reply, r#"{"round":{"curRound":1}}"#).unwrap();
    fs::write(battle.join("UseClothSkillRequest_1.json"), r#"{"type":9}"#).unwrap();
    fs::write(
        battle.join("UseClothSkillReply_1.json"),
        r#"{"round":{"curRound":1}}"#,
    )
    .unwrap();

    fs::write(
        common.join("000101_StartDungeonReply.json"),
        r#"{"round":{"curRound":1}}"#,
    )
    .unwrap();
    fs::write(
        common.join("000102_UseClothSkillRequest.json"),
        r#"{"type":9}"#,
    )
    .unwrap();
    fs::write(
        common.join("000103_UseClothSkillReply.json"),
        r#"{"round":{"curRound":1}}"#,
    )
    .unwrap();
    let enter_req = common.join("000104_EnterQTERoundRequest.json");
    let enter_rep = common.join("000105_EnterQTERoundReply.json");
    let skill_req = common.join("000106_UseQTESkillRequest.json");
    let skill_rep = common.join("000107_UseQTESkillReply.json");
    fs::write(&enter_req, "{}").unwrap();
    fs::write(&enter_rep, r#"{"round":{"fightStep":[]}}"#).unwrap();
    fs::write(&skill_req, r#"{"fromId":-1,"toId":-5}"#).unwrap();
    fs::write(&skill_rep, r#"{"round":{"fightStep":[]}}"#).unwrap();
    fs::write(
        common.join("000108_BeginRoundRequest.json"),
        r#"{"opers":[]}"#,
    )
    .unwrap();
    fs::write(
        common.join("000109_BeginRoundReply.json"),
        r#"{"round":{"curRound":1}}"#,
    )
    .unwrap();

    let captured = CapturedBattle::from_folder(&round_reply).unwrap();
    assert_eq!(captured.rounds.len(), 1);
    assert_eq!(
        captured.rounds[0].qtes,
        vec![CapturedQte {
            enter_request: enter_req,
            enter_reply: Some(enter_rep),
            skills: vec![CapturedQteSkill {
                request: skill_req,
                reply: Some(skill_rep),
            }],
            after_cloth: 1,
        }]
    );

    fs::remove_dir_all(root).unwrap();
}
