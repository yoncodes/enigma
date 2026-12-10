use std::fs;

use sonettobuf::{CustomData, FightEntityInfo, FightTeam};

use super::*;

#[test]
fn talent_snapshot_stays_in_the_current_login_session() {
    let prior = PathBuf::from("20260725_031511_150_000143_AtomicGetInfoReply.json");
    let login = PathBuf::from("20260725_114508_300_000018_LoginReply.json");
    let current = PathBuf::from("20260725_114508_500_000040_AtomicGetInfoReply.json");
    let start = PathBuf::from("20260725_114510_400_000055_StartDungeonReply.json");
    assert_eq!(
        talent_snapshot(vec![prior.clone(), login.clone(), start.clone()]),
        None
    );
    assert_eq!(
        talent_snapshot(vec![prior, login, current.clone(), start]),
        Some(current)
    );
}

#[test]
fn battles_outside_the_timeline_take_the_earliest_complete_talent_snapshot() {
    crate::init_test_config();
    let directory = std::env::temp_dir().join(format!(
        "enigma-preview-atomic-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let common = directory.join("decoded/common");
    let battle = directory.join("decoded/battle1");
    fs::create_dir_all(&common).unwrap();
    fs::create_dir_all(&battle).unwrap();
    let snapshot =
        |nodes: &str| format!(r#"{{"info": {{"talentInfo": {{"unlockNodeIds": {nodes}}}}}}}"#);
    let packets = [
        ("000001_LoginReply", "{}".to_owned()),
        (
            "000002_GetPlayerInfoReply",
            r#"{"playerInfo": {"userId": "7"}}"#.to_owned(),
        ),
        ("000003_AtomicGetInfoReply", snapshot("[1001, 3001]")),
        (
            "000004_AtomicGetInfoReply",
            snapshot("[1001, 3002, 1003, 1007]"),
        ),
        (
            "000005_AtomicGetInfoReply",
            snapshot("[1007, 1001, 3002, 1003, 1008]"),
        ),
        ("000006_LoginReply", "{}".to_owned()),
        (
            "000007_GetPlayerInfoReply",
            r#"{"playerInfo": {"userId": "8"}}"#.to_owned(),
        ),
    ];
    for (name, body) in packets {
        fs::write(
            common.join(format!("20260725_031510_000_{name}.json")),
            body,
        )
        .unwrap();
    }
    let start = battle.join("StartDungeonReply.json");
    fs::write(
        &start,
        r#"{"fight": {"attacker": {"entitys": [{"uid": "10", "userId": "7"}]}}}"#,
    )
    .unwrap();
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                user_id: Some(7),
                ..Default::default()
            }],
            ..Default::default()
        }),
        custom_data: vec![CustomData {
            r#type: Some(CustomDataType::Atomic as i32),
            data: Some(
                r#"{"skillId2NodeIds":{"116385101":[1001,1003,1007],"116385301":[3002]}}"#
                    .to_owned(),
            ),
        }],
        ..Default::default()
    };

    let skills = atomic_side_skills(config::configs::get(), &fight, &start).unwrap();

    assert_eq!(
        skills
            .iter()
            .map(|skill| skill.skill_id)
            .collect::<Vec<_>>(),
        [116385303, 116385103, 116385113]
    );
    fs::remove_dir_all(directory).unwrap();
}
