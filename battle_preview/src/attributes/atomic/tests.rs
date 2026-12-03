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
