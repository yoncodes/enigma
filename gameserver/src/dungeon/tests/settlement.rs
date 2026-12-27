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

#[tokio::test]
async fn prologue_first_fight_defers_refill_and_transitions_to_second_fight() {
    use crate::{
        handlers::{
            dungeon::{on_begin_round, on_fight_end_fight, on_start_dungeon},
            guide::on_finish_guide,
            story::on_update_story,
        },
        net::{
            app::AppState, context::ConnectionContext, outbound::CommandPacket,
            packet::ClientPacket,
        },
        player::{Player, PlayerState},
    };
    use prost::Message;
    use sonettobuf::{
        BeginRoundOper, BeginRoundReply, BeginRoundRequest, CmdId, EndDungeonPush, EndFightPush,
        EndFightRequest, FightGroup, FinishGuideRequest, StartDungeonReply, StartDungeonRequest,
        StoryFinishPush, UpdateGuidePush, UpdateStoryRequest,
    };
    use tokio::sync::mpsc;

    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 31;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'prologue-flow', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(128);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut seq = 1i32;
    let mut next_packet = |cmd_id: CmdId, data: Vec<u8>| {
        let packet = ClientPacket {
            sequence: seq,
            cmd_id: cmd_id as i16,
            up_tag: seq as u8,
            data,
        };
        seq += 1;
        packet
    };

    // 1. Start ep=10001 (chapter 301).
    let mut start1_bytes = Vec::new();
    StartDungeonRequest {
        chapter_id: Some(301),
        episode_id: Some(10001),
        fight_group: Some(FightGroup::default()),
        multiplication: Some(1),
        ..Default::default()
    }
    .encode(&mut start1_bytes)
    .unwrap();
    on_start_dungeon(&mut ctx, next_packet(CmdId::StartDungeonCmd, start1_bytes))
        .await
        .unwrap();

    let mut start1_reply = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Reply {
            cmd_id: CmdId::StartDungeonCmd,
            body,
            ..
        } = packet
        {
            start1_reply = Some(StartDungeonReply::decode(&*body).unwrap());
        }
    }
    let start1_reply = start1_reply.expect("ep 10001 StartDungeonReply");
    assert_eq!(
        start1_reply.round.as_ref().unwrap().team_a_cards1.len(),
        5,
        "ep 10001 opening hand should have 5 configured cards"
    );

    // 2. Round 1 of ep=10001: play cards 5 and 4 targeting Drummer (-3).
    let mut r1_bytes = Vec::new();
    BeginRoundRequest {
        opers: vec![
            BeginRoundOper {
                oper_type: Some(2),
                param1: Some(5),
                to_id: Some(-3),
                ..Default::default()
            },
            BeginRoundOper {
                oper_type: Some(2),
                param1: Some(4),
                to_id: Some(-3),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
    .encode(&mut r1_bytes)
    .unwrap();
    on_begin_round(&mut ctx, next_packet(CmdId::BeginRoundCmd, r1_bytes))
        .await
        .unwrap();

    let mut r1_reply = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Reply {
            cmd_id: CmdId::BeginRoundCmd,
            body,
            ..
        } = packet
        {
            r1_reply = Some(BeginRoundReply::decode(&*body).unwrap());
        }
    }
    let r1_round = r1_reply
        .expect("ep 10001 R1 reply")
        .round
        .expect("ep 10001 R1 round");
    assert!(
        r1_round.before_cards2.is_empty() && r1_round.team_a_cards2.is_empty(),
        "ep 10001 R1 must defer post-action refill out of DEALCARD2"
    );
    assert_eq!(r1_round.before_cards1.len(), 3);
    assert_eq!(r1_round.team_a_cards1.len(), 2);

    // 3. Round 2 of ep=10001: combine card 5 into card 3, play buff (4) and combined card (3) on Trianglist (-4).
    let mut r2_bytes = Vec::new();
    BeginRoundRequest {
        opers: vec![
            BeginRoundOper {
                oper_type: Some(1),
                param1: Some(5),
                param2: Some(3),
                ..Default::default()
            },
            BeginRoundOper {
                oper_type: Some(2),
                param1: Some(4),
                to_id: Some(-1),
                ..Default::default()
            },
            BeginRoundOper {
                oper_type: Some(2),
                param1: Some(3),
                to_id: Some(-4),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
    .encode(&mut r2_bytes)
    .unwrap();
    on_begin_round(&mut ctx, next_packet(CmdId::BeginRoundCmd, r2_bytes))
        .await
        .unwrap();

    let mut r2_reply = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Reply {
            cmd_id: CmdId::BeginRoundCmd,
            body,
            ..
        } = packet
        {
            r2_reply = Some(BeginRoundReply::decode(&*body).unwrap());
        }
    }
    assert_eq!(
        r2_reply.unwrap().round.unwrap().is_finish,
        Some(true),
        "ep 10001 should finish after R2"
    );

    // 4. EndFight(false) -> emits EndDungeonPush and EndFightPush.
    let mut end_bytes = Vec::new();
    EndFightRequest {
        is_abort: Some(false),
    }
    .encode(&mut end_bytes)
    .unwrap();
    on_fight_end_fight(&mut ctx, next_packet(CmdId::FightEndFightCmd, end_bytes))
        .await
        .unwrap();
    let mut saw_end_dungeon = false;
    let mut saw_end_fight = false;
    while let Ok(packet) = packets.try_recv() {
        match packet {
            CommandPacket::Push {
                cmd_id: CmdId::DungeonEndDungeonPushCmd,
                body,
                ..
            } => {
                let push = EndDungeonPush::decode(&*body).unwrap();
                assert_eq!(push.episode_id, Some(10001));
                assert_eq!(push.star, Some(2));
                saw_end_dungeon = true;
            }
            CommandPacket::Push {
                cmd_id: CmdId::FightEndFightPushCmd,
                body,
                ..
            } => {
                let push = EndFightPush::decode(&*body).unwrap();
                assert_eq!(push.record.unwrap().fight_result, Some(1));
                saw_end_fight = true;
            }
            _ => {}
        }
    }
    assert!(saw_end_dungeon && saw_end_fight);

    // 5. Guide 101 step 29 -> Story 100004 -> Guide 101 step 34 -> StartDungeon(301, 10002).
    let mut guide29_bytes = Vec::new();
    FinishGuideRequest {
        guide_id: 101,
        step_id: 29,
    }
    .encode(&mut guide29_bytes)
    .unwrap();
    on_finish_guide(&mut ctx, next_packet(CmdId::FinishGuideCmd, guide29_bytes))
        .await
        .unwrap();
    let mut saw_guide29 = false;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push {
            cmd_id: CmdId::UpdateGuidePushCmd,
            body,
            ..
        } = packet
        {
            let push = UpdateGuidePush::decode(&*body).unwrap();
            assert_eq!(push.guide_infos[0].step_id, 29);
            saw_guide29 = true;
        }
    }
    assert!(saw_guide29);

    let mut story_bytes = Vec::new();
    UpdateStoryRequest {
        story_id: Some(100004),
        step_id: Some(-1),
        favor: Some(0),
    }
    .encode(&mut story_bytes)
    .unwrap();
    on_update_story(&mut ctx, next_packet(CmdId::UpdateStoryCmd, story_bytes))
        .await
        .unwrap();
    let mut saw_story = false;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push {
            cmd_id: CmdId::StoryFinishPushCmd,
            body,
            ..
        } = packet
        {
            let push = StoryFinishPush::decode(&*body).unwrap();
            assert_eq!(push.story_id, Some(100004));
            saw_story = true;
        }
    }
    assert!(saw_story);

    let mut guide34_bytes = Vec::new();
    FinishGuideRequest {
        guide_id: 101,
        step_id: 34,
    }
    .encode(&mut guide34_bytes)
    .unwrap();
    on_finish_guide(&mut ctx, next_packet(CmdId::FinishGuideCmd, guide34_bytes))
        .await
        .unwrap();
    while packets.try_recv().is_ok() {}

    let mut start2_bytes = Vec::new();
    StartDungeonRequest {
        chapter_id: Some(301),
        episode_id: Some(10002),
        fight_group: Some(FightGroup::default()),
        multiplication: Some(1),
        ..Default::default()
    }
    .encode(&mut start2_bytes)
    .unwrap();
    on_start_dungeon(&mut ctx, next_packet(CmdId::StartDungeonCmd, start2_bytes))
        .await
        .unwrap();
    let mut start2_reply = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Reply {
            cmd_id: CmdId::StartDungeonCmd,
            body,
            ..
        } = packet
        {
            start2_reply = Some(StartDungeonReply::decode(&*body).unwrap());
        }
    }
    let start2_reply = start2_reply.expect("ep 10002 StartDungeonReply");
    assert_eq!(start2_reply.fight.unwrap().episode_id, Some(10002));
}
