use super::*;
use sonettobuf::{
    EndDungeonPush, EndDungeonReply, EndDungeonRequest, EndFightReply, EndFightRequest,
    StartDungeonReply, StartDungeonRequest, UpdateTaskPush, WeekwalkInfoUpdatePush,
};

#[tokio::test]
async fn fight_end_victory_advances_weekwalk() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 923;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'weekwalk-fight-end', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(8);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));
    let info = ctx
        .player()
        .unwrap()
        .weekwalk
        .info(ctx.state.db)
        .await
        .unwrap()
        .info
        .unwrap();
    let map = &info.map_info[0];
    let element_id = map.element_infos[0].element_id.unwrap();
    let db = ctx.state.db;
    ctx.player()
        .unwrap()
        .weekwalk
        .dialog(db, map.id.unwrap(), element_id, 0)
        .await
        .unwrap();
    ctx.player_mut()
        .unwrap()
        .weekwalk
        .select_battle(db, map.id.unwrap(), element_id)
        .await
        .unwrap();
    let context = ctx.player().unwrap().weekwalk.selected_battle().unwrap();
    let fight_id = database::db::game::battle::create_fight_instance(
        ctx.state.db,
        database::db::game::battle::NewFightInstance {
            user_id: player_id,
            episode_id: 90101,
            battle_id: context.battle_id,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();
    ctx.player_mut()
        .unwrap()
        .battle
        .restore_active(crate::player::battle::ActiveBattle {
            chapter_id: 901,
            episode_id: 90101,
            battle_id: context.battle_id,
            fight_id: Some(fight_id),
            runtime: victory_runtime(context.battle_id),
            weekwalk_context: Some(context),
            ..Default::default()
        });
    assert!(
        ctx.player()
            .unwrap()
            .battle
            .active_snapshot()
            .unwrap()
            .is_victory()
    );

    let mut data = Vec::new();
    EndFightRequest {
        is_abort: Some(false),
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::FightEndFightCmd as i16,
            up_tag: 54,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let packet = packets.recv().await.unwrap();
    let actual = match &packet {
        CommandPacket::Reply { cmd_id, .. } | CommandPacket::Push { cmd_id, .. } => *cmd_id,
    };
    let CommandPacket::Push {
        cmd_id: CmdId::WeekwalkInfoUpdatePushCmd,
        body,
        ..
    } = packet
    else {
        panic!("Weekwalk victory did not project its progression: {actual:?}");
    };
    let update = WeekwalkInfoUpdatePush::decode(&*body)
        .unwrap()
        .info
        .unwrap();
    let updated_map = &update.map_info[0];
    assert_eq!(updated_map.element_infos.len(), 5);
    assert!(updated_map.element_infos.iter().any(|element| {
        element.element_id == Some(element_id)
            && element.is_finish == Some(false)
            && element.index == Some(2)
    }));
    let CommandPacket::Push {
        cmd_id: CmdId::UpdateTaskPushCmd,
        body,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk victory did not update its reward tasks");
    };
    let task_update = UpdateTaskPush::decode(&*body).unwrap();
    let threshold = task_update
        .task_info
        .iter()
        .find(|task| task.id == 73011)
        .unwrap();
    assert_eq!(threshold.progress, 2);
    assert!(threshold.has_finished);
    let CommandPacket::Push {
        cmd_id: CmdId::DungeonEndDungeonPushCmd,
        body,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk victory did not push dungeon settlement summary");
    };
    let end_dungeon = EndDungeonPush::decode(&*body).unwrap();
    assert_eq!(end_dungeon.chapter_id, Some(901));
    assert_eq!(end_dungeon.episode_id, Some(90101));
    assert_eq!(end_dungeon.star, Some(2));
    let CommandPacket::Push {
        cmd_id: CmdId::UpdateAchievementPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk victory did not push achievement progress");
    };
    let CommandPacket::Push {
        cmd_id: CmdId::FightEndFightPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk victory did not end its fight");
    };
    let CommandPacket::Reply {
        cmd_id: CmdId::FightEndFightCmd,
        body,
        result_code: 0,
        up_tag: 54,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk victory did not reply");
    };
    EndFightReply::decode(&*body).unwrap();
    assert!(packets.try_recv().is_err());
    assert!(!ctx.player().unwrap().battle.has_active());
}

#[tokio::test]
async fn dungeon_end_victory_advances_weekwalk_without_dungeon_settlement() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 921;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'weekwalk-dungeon-end', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(8);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let info = ctx
        .player()
        .unwrap()
        .weekwalk
        .info(ctx.state.db)
        .await
        .unwrap()
        .info
        .unwrap();
    let map = info.map_info.first().unwrap();
    let element_id = map.element_infos.first().unwrap().element_id.unwrap();
    let map_id = map.id.unwrap();
    let db = ctx.state.db;
    ctx.player()
        .unwrap()
        .weekwalk
        .dialog(db, map_id, element_id, 0)
        .await
        .unwrap();
    ctx.player_mut()
        .unwrap()
        .weekwalk
        .select_battle(db, map_id, element_id)
        .await
        .unwrap();
    let context = ctx.player().unwrap().weekwalk.selected_battle().unwrap();
    let fight_id = database::db::game::battle::create_fight_instance(
        ctx.state.db,
        database::db::game::battle::NewFightInstance {
            user_id: player_id,
            episode_id: 90101,
            battle_id: context.battle_id,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();
    ctx.player_mut()
        .unwrap()
        .battle
        .restore_active(crate::player::battle::ActiveBattle {
            chapter_id: 901,
            episode_id: 90101,
            battle_id: context.battle_id,
            fight_id: Some(fight_id),
            runtime: victory_runtime(context.battle_id),
            weekwalk_context: Some(context),
            ..Default::default()
        });
    assert!(
        ctx.player()
            .unwrap()
            .battle
            .active_snapshot()
            .unwrap()
            .is_victory()
    );

    let mut data = Vec::new();
    EndDungeonRequest {
        is_abort: Some(false),
        ..Default::default()
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::DungeonEndDungeonCmd as i16,
            up_tag: 61,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let packet = packets.recv().await.unwrap();
    let actual = match &packet {
        CommandPacket::Reply { cmd_id, .. } | CommandPacket::Push { cmd_id, .. } => *cmd_id,
    };
    let CommandPacket::Push {
        cmd_id: CmdId::WeekwalkInfoUpdatePushCmd,
        body,
        ..
    } = packet
    else {
        panic!("DungeonEnd did not project Weekwalk progression: {actual:?}");
    };
    let update = WeekwalkInfoUpdatePush::decode(&*body)
        .unwrap()
        .info
        .unwrap();
    assert_eq!(update.map_info[0].element_infos.len(), 5);
    let CommandPacket::Push {
        cmd_id: CmdId::UpdateTaskPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("DungeonEnd did not update Weekwalk reward tasks");
    };
    let CommandPacket::Reply {
        cmd_id: CmdId::DungeonEndDungeonCmd,
        body,
        result_code: 0,
        up_tag: 61,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("DungeonEnd did not reply");
    };
    EndDungeonReply::decode(&*body).unwrap();
    assert!(packets.try_recv().is_err());
    assert!(!ctx.player().unwrap().battle.has_active());
    assert!(
        database::db::game::battle::load_active_fight(ctx.state.db, player_id)
            .await
            .unwrap()
            .is_none()
    );
    let dungeon_rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_dungeons WHERE user_id = ?")
            .bind(player_id)
            .fetch_one(ctx.state.db)
            .await
            .unwrap();
    assert_eq!(dungeon_rows, 0);
}

#[tokio::test]
async fn ordinary_zero_battle_episode_stays_battleless() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 922;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'battleless-sentinel', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    let mut episode = None;
    for candidate in configs::get().episode.iter().filter(|episode| {
        episode.r#type != 9
            && episode.battle_id == 0
            && episode.first_battle_id == 0
            && episode.cost.is_empty()
            && episode.first_bonus == 0
            && episode.bonus == 0
            && episode.reward == 0
    }) {
        if crate::dungeon::can_start_episode(&pool, player_id, candidate.chapter_id, candidate.id)
            .await
            .unwrap()
        {
            episode = Some(candidate);
            break;
        }
    }
    let episode = episode.expect("config must contain an ordinary battleless episode");
    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(64);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut data = Vec::new();
    StartDungeonRequest {
        chapter_id: Some(episode.chapter_id),
        episode_id: Some(episode.id),
        multiplication: Some(1),
        ..Default::default()
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 71,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();

    let mut reply = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Reply {
            cmd_id: CmdId::StartDungeonCmd,
            body,
            result_code: 0,
            up_tag: 71,
            ..
        } = packet
        {
            reply = Some(StartDungeonReply::decode(&*body).unwrap());
        }
    }
    let reply = reply.expect("battleless start must reply");
    assert!(reply.fight.is_none());
    assert!(reply.round.is_none());
    assert!(!ctx.player().unwrap().battle.has_active());
}
