use super::*;
use crate::{types::red_dot_id::RedDotId, util::task_events};
use database::db::game::achievements::AchievementSnapshotScope;
use sonettobuf::{
    PlayerCardInfoPush, ReadNewAchievementReply, ReadNewAchievementRequest, UpdateAchievementPush,
};

#[tokio::test]
async fn read_new_achievement_omits_update_push_when_already_read() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 941;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'read-new-ach', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_achievements
         (user_id, achievement_id, progress, has_finish, is_new, finish_time, created_at, updated_at)
         VALUES (?, 41250701, 1, 1, 1, 10, 10, 10)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(8);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let request = ClientPacket {
        sequence: 1,
        cmd_id: CmdId::ReadNewAchievementCmd as i16,
        up_tag: 7,
        data: ReadNewAchievementRequest {
            ids: vec![41250701],
        }
        .encode_to_vec(),
    }
    .encode();

    dispatch_command(&mut ctx, request.clone()).await.unwrap();
    let CommandPacket::Push {
        cmd_id: CmdId::UpdateAchievementPushCmd,
        body,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("first ReadNewAchievement did not emit UpdateAchievementPushCmd");
    };
    let push = UpdateAchievementPush::decode(&*body).unwrap();
    assert_eq!(push.infos.len(), 1);
    assert_eq!(push.infos[0].new, Some(false));

    let CommandPacket::Push {
        cmd_id: CmdId::UpdateRedDotPushCmd,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("first ReadNewAchievement did not emit UpdateRedDotPushCmd");
    };
    let CommandPacket::Reply {
        cmd_id: CmdId::ReadNewAchievementCmd,
        body,
        result_code: 0,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("first ReadNewAchievement did not reply");
    };
    assert_eq!(
        ReadNewAchievementReply::decode(&*body).unwrap().ids,
        vec![41250701]
    );
    assert!(packets.try_recv().is_err());

    dispatch_command(&mut ctx, request).await.unwrap();
    let CommandPacket::Push {
        cmd_id: CmdId::UpdateRedDotPushCmd,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("repeat ReadNewAchievement should skip UpdateAchievementPushCmd and send red dot");
    };
    let CommandPacket::Reply {
        cmd_id: CmdId::ReadNewAchievementCmd,
        result_code: 0,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("repeat ReadNewAchievement did not reply");
    };
    assert!(packets.try_recv().is_err());
}

#[tokio::test]
async fn live_snapshot_reconciliation_pushes_update_card_and_red_dot_on_finish() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 942;
    sqlx::query(
        "INSERT INTO users (id, username, level, created_at, updated_at)
         VALUES (?, 'live-snap-ach', 1, 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO player_info (player_id, created_at, updated_at) VALUES (?, 0, 0)")
        .bind(player_id)
        .execute(&pool)
        .await
        .unwrap();

    let equip_task = configs::get()
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "EquipLvReachCount" && t.max_progress == 1)
        .unwrap();
    sqlx::query(
        "INSERT INTO equipment (uid, user_id, equip_id, level, exp, break_lv, count, is_lock, refine_lv, created_at, updated_at)
         VALUES (1, ?, 1001, 60, 0, 3, 1, 0, 1, 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(8);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    task_events::sync_snapshot_achievements(
        &mut ctx,
        player_id,
        AchievementSnapshotScope::Equipment,
    )
    .await
    .unwrap();

    let CommandPacket::Push {
        cmd_id: CmdId::UpdateAchievementPushCmd,
        body,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("live snapshot finish did not emit UpdateAchievementPushCmd");
    };
    let push = UpdateAchievementPush::decode(&*body).unwrap();
    assert!(
        push.infos
            .iter()
            .any(|info| info.id == Some(equip_task.id) && info.has_finish == Some(true))
    );

    let CommandPacket::Push {
        cmd_id: CmdId::PlayerCardInfoPushCmd,
        body,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("live snapshot finish did not emit PlayerCardInfoPushCmd");
    };
    let card = PlayerCardInfoPush::decode(&*body)
        .unwrap()
        .player_card_info
        .unwrap();
    assert!(card.achievement_count.unwrap_or_default() >= 1);

    let CommandPacket::Push {
        cmd_id: CmdId::UpdateRedDotPushCmd,
        body,
        ..
    } = packets.try_recv().unwrap()
    else {
        panic!("live snapshot finish did not emit UpdateRedDotPushCmd");
    };
    let red_dot = UpdateRedDotPush::decode(&*body).unwrap();
    assert!(
        red_dot
            .red_dot_infos
            .iter()
            .any(|group| group.define_id == RedDotId::AchievementFinish.id())
    );
    assert!(packets.try_recv().is_err());

    task_events::sync_snapshot_achievements(
        &mut ctx,
        player_id,
        AchievementSnapshotScope::Equipment,
    )
    .await
    .unwrap();
    assert!(packets.try_recv().is_err());
}
