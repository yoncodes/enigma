use super::*;

#[tokio::test]
async fn seedless_record_does_not_block_its_first_replayable_replacement() {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO dungeon_records
         (user_id, episode_id, record_round, hero_list, sub_hero_list, cloth_id, equips, version, created_at, oper_records)
         VALUES (9, 10101, 1, '[]', '[]', 1, '[]', 7, 0, '[]')",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert_eq!(
        dungeons::dungeon_record_round(&pool, 9, 10101)
            .await
            .unwrap(),
        None
    );

    let seed = u64::MAX - 9;
    let record = dungeons::prepare_dungeon_record(&pool, 9, 7, seed, &Default::default(), &[])
        .await
        .unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(
        dungeons::save_prepared_dungeon_record_if_faster_in_transaction(
            &mut tx, 9, 10101, 5, &record,
        )
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    assert_eq!(
        dungeons::load_dungeon_record_seed(&pool, 9, 10101)
            .await
            .unwrap(),
        Some(seed)
    );
}

#[tokio::test]
async fn battleless_settlement_rolls_back_its_entry_cost_on_failure() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
             VALUES (24, 'battleless', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 24)
        .await
        .unwrap();
    sqlx::query("UPDATE currencies SET quantity = 100 WHERE user_id = 24 AND currency_id = 4")
        .execute(&pool)
        .await
        .unwrap();
    let episode = configs::get().episode.get(1000002).unwrap();
    let currency_before: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 24 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let result = settle_battleless(
        &pool,
        24,
        -1,
        episode.id,
        DungeonCompletion {
            star: 1,
            total_round: 0,
            multiplier: 1,
            fight_group: None,
        },
        &Default::default(),
    )
    .await;

    assert!(result.is_err());
    let currency_after: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 24 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after, currency_before);

    settle_battleless(
        &pool,
        24,
        episode.chapter_id,
        episode.id,
        DungeonCompletion {
            star: 1,
            total_round: 0,
            multiplier: 1,
            fight_group: None,
        },
        &Default::default(),
    )
    .await
    .unwrap();
    let currency_after_commit: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 24 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after_commit, currency_before - 6);

    let replay = settle_battleless(
        &pool,
        24,
        episode.chapter_id,
        episode.id,
        DungeonCompletion {
            star: 1,
            total_round: 0,
            multiplier: 1,
            fight_group: None,
        },
        &Default::default(),
    )
    .await
    .unwrap();
    assert_eq!(replay.dungeon.end_dungeon.first_pass, Some(false));
    assert!(replay.dungeon.end_dungeon.first_bonus.is_empty());
    assert!(replay.cost.currency_ids.is_empty());
    let currency_after_retry: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 24 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after_retry, currency_after_commit);
}

#[tokio::test]
async fn refund_commits_with_active_fight_finalization() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
             VALUES (25, 'refund', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 25)
        .await
        .unwrap();
    let episode = configs::get().episode.get(10101).unwrap();
    let fight_id = battle_db::create_fight_instance(
        &pool,
        battle_db::NewFightInstance {
            user_id: 25,
            episode_id: episode.id,
            battle_id: episode.battle_id,
            multiplication: 2,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();
    let currency_before: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 25 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let stored = battle_db::load_active_fight(&pool, 25)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.multiplication, 2);
    let active = ActiveBattle {
        fight_id: Some(fight_id + 1),
        episode_id: episode.id,
        multiplication: Some(stored.multiplication),
        ..Default::default()
    };

    assert!(settle_refund(&pool, 25, &active, false).await.is_err());
    let currency_after_failure: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 25 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after_failure, currency_before);
    assert!(
        battle_db::load_active_fight(&pool, 25)
            .await
            .unwrap()
            .is_some()
    );

    settle_checkpoint_refund(&pool, 25, fight_id, reward::parse("2#4#16"))
        .await
        .unwrap();
    let currency_after_commit: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 25 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after_commit, currency_before + 16);
    assert!(
        battle_db::load_active_fight(&pool, 25)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn point_reward_claim_uses_shared_progress_and_is_idempotent() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (26, 'point-reward', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 26)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE user_dungeon_reward_points
         SET reward_point = 10
         WHERE user_id = 26 AND chapter_id = 0",
    )
    .execute(&pool)
    .await
    .unwrap();
    let currency_before: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 26 AND currency_id = 2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();

    let claim = logic::dungeon::DungeonManager::new(26)
        .claim_point_rewards(&pool, vec![1])
        .await
        .unwrap();

    assert_eq!(claim.reply.id, vec![1]);
    let currency_after: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 26 AND currency_id = 2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after, currency_before + 50);
    let points = dungeons::get_reward_points(&pool, 26).await.unwrap();
    assert_eq!(points[0].has_get_point_reward_ids, vec![1]);
    assert!(
        logic::dungeon::DungeonManager::new(26)
            .claim_point_rewards(&pool, vec![1])
            .await
            .is_err()
    );
    let currency_after_retry: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 26 AND currency_id = 2",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(currency_after_retry, currency_after);
}

#[tokio::test]
async fn battleless_two_step_start_and_end_tracks_star_zero_reward_points_and_replay() {
    use crate::{
        handlers::dungeon::{on_dungeon_end_dungeon, on_start_dungeon},
        net::{
            app::AppState, context::ConnectionContext, outbound::CommandPacket,
            packet::ClientPacket,
        },
        player::{Player, PlayerState},
    };
    use prost::Message;
    use sonettobuf::{
        CmdId, DungeonUpdatePush, EndDungeonPush, EndDungeonRequest, RewardPointUpdatePush,
        StartDungeonReply, StartDungeonRequest,
    };
    use tokio::sync::mpsc;

    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 27;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'battleless-2step', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    // Unlock prerequisite episode 10101 (and its stories) for battleless story stage 10102.
    logic::dungeon::DungeonManager::new(player_id)
        .unlock_stage(&pool, 10101)
        .await
        .unwrap();
    let points_before = dungeons::get_reward_points(&pool, player_id)
        .await
        .unwrap()
        .into_iter()
        .find(|points| points.chapter_id == 0)
        .map_or(0, |points| points.reward_point);

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(64);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut start_data = Vec::new();
    StartDungeonRequest {
        chapter_id: Some(101),
        episode_id: Some(10102),
        ..Default::default()
    }
    .encode(&mut start_data)
    .unwrap();
    on_start_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 1,
            data: start_data.clone(),
        },
    )
    .await
    .unwrap();

    let mut start_update = None;
    let mut start_reply = None;
    while let Ok(packet) = packets.try_recv() {
        match packet {
            CommandPacket::Push {
                cmd_id: CmdId::DungeonUpdatePushCmd,
                body,
                ..
            } => start_update = Some(DungeonUpdatePush::decode(&*body).unwrap()),
            CommandPacket::Reply {
                cmd_id: CmdId::StartDungeonCmd,
                body,
                ..
            } => start_reply = Some(StartDungeonReply::decode(&*body).unwrap()),
            CommandPacket::Push {
                cmd_id: CmdId::DungeonEndDungeonPushCmd,
                ..
            } => panic!("battleless StartDungeon must not settle before EndDungeon"),
            _ => {}
        }
    }
    assert_eq!(
        start_update
            .unwrap()
            .dungeon_info
            .and_then(|info| info.star),
        Some(0)
    );
    let start_reply = start_reply.unwrap();
    assert!(start_reply.fight.is_none());
    assert!(start_reply.round.is_none());
    assert_eq!(
        dungeons::episode_star(ctx.state.db, player_id, 10102)
            .await
            .unwrap(),
        0
    );

    let mut end_data = Vec::new();
    EndDungeonRequest {
        is_abort: Some(false),
        ..Default::default()
    }
    .encode(&mut end_data)
    .unwrap();
    on_dungeon_end_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 2,
            cmd_id: CmdId::DungeonEndDungeonCmd as i16,
            up_tag: 2,
            data: end_data.clone(),
        },
    )
    .await
    .unwrap();

    let mut reward_point_push = None;
    let mut end_push = None;
    while let Ok(packet) = packets.try_recv() {
        match packet {
            CommandPacket::Push {
                cmd_id: CmdId::RewardPointUpdatePushCmd,
                body,
                ..
            } => reward_point_push = Some(RewardPointUpdatePush::decode(&*body).unwrap()),
            CommandPacket::Push {
                cmd_id: CmdId::DungeonEndDungeonPushCmd,
                body,
                ..
            } => end_push = Some(EndDungeonPush::decode(&*body).unwrap()),
            _ => {}
        }
    }
    let reward_point_push = reward_point_push.unwrap();
    assert_eq!(reward_point_push.chapter_id, Some(0));
    assert_eq!(reward_point_push.value, Some(points_before + 1));
    let end_push = end_push.unwrap();
    assert_eq!(end_push.star, Some(1));
    assert_eq!(end_push.first_pass, Some(true));
    assert_eq!(
        dungeons::episode_star(ctx.state.db, player_id, 10102)
            .await
            .unwrap(),
        1
    );

    // Replaying an already-cleared battleless episode succeeds without re-emitting
    // star-0 DungeonUpdatePush or duplicate reward points.
    on_start_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 3,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 3,
            data: start_data,
        },
    )
    .await
    .unwrap();
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push { cmd_id, .. } = packet {
            assert_ne!(cmd_id, CmdId::DungeonUpdatePushCmd);
        }
    }
    on_dungeon_end_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 4,
            cmd_id: CmdId::DungeonEndDungeonCmd as i16,
            up_tag: 4,
            data: end_data,
        },
    )
    .await
    .unwrap();
    let mut replay_end = None;
    while let Ok(packet) = packets.try_recv() {
        match packet {
            CommandPacket::Push {
                cmd_id: CmdId::RewardPointUpdatePushCmd,
                ..
            } => panic!("replay of cleared battleless episode must not grant reward points"),
            CommandPacket::Push {
                cmd_id: CmdId::DungeonEndDungeonPushCmd,
                body,
                ..
            } => replay_end = Some(EndDungeonPush::decode(&*body).unwrap()),
            _ => {}
        }
    }
    assert_eq!(replay_end.unwrap().first_pass, Some(false));
}

#[tokio::test]
async fn battleless_abort_keeps_zero_star_without_consuming_cost() {
    use crate::{
        handlers::dungeon::{on_dungeon_end_dungeon, on_start_dungeon},
        net::{
            app::AppState, context::ConnectionContext, outbound::CommandPacket,
            packet::ClientPacket,
        },
        player::{Player, PlayerState},
    };
    use prost::Message;
    use sonettobuf::{CmdId, EndDungeonPush, EndDungeonRequest, StartDungeonRequest};
    use tokio::sync::mpsc;

    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 28;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'battleless-abort', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    sqlx::query("UPDATE currencies SET quantity = 50 WHERE user_id = ? AND currency_id = 4")
        .bind(player_id)
        .execute(&pool)
        .await
        .unwrap();
    let episode = configs::get().episode.get(1000002).unwrap();
    if episode.pre_episode > 0 {
        let pre = configs::get().episode.get(episode.pre_episode).unwrap();
        dungeons::update_dungeon_progress(&pool, player_id, pre.chapter_id, pre.id, 1)
            .await
            .unwrap();
    }

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(64);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut start_data = Vec::new();
    StartDungeonRequest {
        chapter_id: Some(episode.chapter_id),
        episode_id: Some(episode.id),
        ..Default::default()
    }
    .encode(&mut start_data)
    .unwrap();
    on_start_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 1,
            data: start_data,
        },
    )
    .await
    .unwrap();
    while packets.try_recv().is_ok() {}
    let stamina_after_start: i32 =
        sqlx::query_scalar("SELECT quantity FROM currencies WHERE user_id = ? AND currency_id = 4")
            .bind(player_id)
            .fetch_one(ctx.state.db)
            .await
            .unwrap();
    assert_eq!(stamina_after_start, 50);

    let mut abort_data = Vec::new();
    EndDungeonRequest {
        is_abort: Some(true),
        ..Default::default()
    }
    .encode(&mut abort_data)
    .unwrap();
    on_dungeon_end_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 2,
            cmd_id: CmdId::DungeonEndDungeonCmd as i16,
            up_tag: 2,
            data: abort_data,
        },
    )
    .await
    .unwrap();

    let mut end_push = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push {
            cmd_id: CmdId::DungeonEndDungeonPushCmd,
            body,
            ..
        } = packet
        {
            end_push = Some(EndDungeonPush::decode(&*body).unwrap());
        }
    }
    assert_eq!(end_push.unwrap().star, Some(0));
    assert_eq!(
        dungeons::episode_star(ctx.state.db, player_id, episode.id)
            .await
            .unwrap(),
        0
    );
    let stamina_after_abort: i32 =
        sqlx::query_scalar("SELECT quantity FROM currencies WHERE user_id = ? AND currency_id = 4")
            .bind(player_id)
            .fetch_one(ctx.state.db)
            .await
            .unwrap();
    assert_eq!(stamina_after_abort, 50);
}
