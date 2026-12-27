use super::*;
use crate::{
    net::{app::AppState, context::ConnectionContext, outbound::CommandPacket},
    player::{Player, PlayerState},
};
use config::configs;
use prost::Message;
use sonettobuf::{CmdId, TeachingUpdateInfoPush};
use sqlx::SqlitePool;
use tokio::sync::mpsc;

async fn test_context(player_id: i64) -> (ConnectionContext, mpsc::Receiver<CommandPacket>) {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, ?, 0, 0)",
    )
    .bind(player_id)
    .bind(format!("teaching-settlement-{player_id}"))
    .execute(&pool)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, packets) = mpsc::channel(4096);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));
    (ctx, packets)
}

fn empty_settlement() -> dungeon::DungeonSettlement {
    dungeon::DungeonSettlement {
        kill_count: 0,
        multiplier: 1,
        cost: logic::reward::ConsumedRewards::default(),
        reward_point: None,
        hero_ids: Vec::new(),
        rewards: logic::reward::AppliedRewards::default(),
        dungeon_update: sonettobuf::DungeonUpdatePush::default(),
        open_infos: Vec::new(),
        end_dungeon: sonettobuf::EndDungeonPush::default(),
        act153_push: None,
        compose_push: None,
        tasks: Vec::new(),
    }
}

#[tokio::test]
async fn teaching_settlement_push_precedes_dungeon_settlement_pushes() {
    let player_id = 905;
    let (mut ctx, mut packets) = test_context(player_id).await;
    let episode_id = configs::get().teaching_episode.iter().next().unwrap().id;
    let chapter_id = configs::get().episode.get(episode_id).unwrap().chapter_id;
    sqlx::query(
        "INSERT INTO user_dungeons
         (user_id, chapter_id, episode_id, star, challenge_count, has_record,
          left_return_all_num, today_pass_num, today_total_num, created_at, updated_at)
         VALUES (?, ?, ?, 1, 0, 0, 1, 0, 0, 0, 0)",
    )
    .bind(player_id)
    .bind(chapter_id)
    .bind(episode_id)
    .execute(ctx.state.db)
    .await
    .unwrap();

    send_completed_dungeon(
        &mut ctx,
        player_id,
        chapter_id,
        episode_id,
        empty_settlement(),
    )
    .await
    .unwrap();

    let mut push_ids = Vec::new();
    let mut teaching_body = None;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push { cmd_id, body, .. } = packet {
            push_ids.push(cmd_id);
            if cmd_id == CmdId::TeachingUpdateInfoPushCmd {
                teaching_body = Some(body);
            }
        }
    }
    let teaching_index = push_ids
        .iter()
        .position(|cmd_id| *cmd_id == CmdId::TeachingUpdateInfoPushCmd)
        .unwrap();
    let dungeon_update_index = push_ids
        .iter()
        .position(|cmd_id| *cmd_id == CmdId::DungeonUpdatePushCmd)
        .unwrap();
    let dungeon_end_index = push_ids
        .iter()
        .position(|cmd_id| *cmd_id == CmdId::DungeonEndDungeonPushCmd)
        .unwrap();
    assert!(teaching_index < dungeon_update_index);
    assert!(teaching_index < dungeon_end_index);

    let push = TeachingUpdateInfoPush::decode(&*teaching_body.unwrap()).unwrap();
    assert_eq!(
        push.teaching_info,
        Some(
            logic::teaching::snapshot(ctx.state.db, player_id)
                .await
                .unwrap()
        )
    );
}

#[tokio::test]
async fn non_teaching_settlement_does_not_emit_teaching_update() {
    let player_id = 906;
    let (mut ctx, mut packets) = test_context(player_id).await;
    let episode = configs::get()
        .episode
        .iter()
        .find(|episode| !logic::teaching::is_teaching_episode(episode.id))
        .unwrap();

    send_completed_dungeon(
        &mut ctx,
        player_id,
        episode.chapter_id,
        episode.id,
        empty_settlement(),
    )
    .await
    .unwrap();

    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push { cmd_id, .. } = packet {
            assert_ne!(cmd_id, CmdId::TeachingUpdateInfoPushCmd);
        }
    }
}

#[tokio::test]
async fn completed_battle_routes_defeated_enemies_to_activity233_tasks() {
    let player_id = 907;
    let (mut ctx, _packets) = test_context(player_id).await;
    let episode = configs::get()
        .episode
        .iter()
        .find(|episode| !logic::teaching::is_teaching_episode(episode.id))
        .unwrap();
    let mut settlement = empty_settlement();
    settlement.kill_count = 7;

    send_completed_dungeon(
        &mut ctx,
        player_id,
        episode.chapter_id,
        episode.id,
        settlement,
    )
    .await
    .unwrap();

    let task = database::db::game::tasks::get_by_id(ctx.state.db, player_id, 790006)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(task.progress, 7);
    assert_eq!(
        task.type_id,
        database::db::game::tasks::TaskType::ActBp.id()
    );
}

#[tokio::test]
async fn pneuma_clear_counts_in_the_day_it_settles_in_both_reset_orders() {
    let now = common::time::ServerTime::now_ms();
    let previous_day = common::time::ServerTime::server_day_start_ms(now) - 1;
    for (player_id, reset_before_clear) in [(908, false), (909, true)] {
        let (mut ctx, _packets) = test_context(player_id).await;
        let pool = ctx.state.db;
        database::db::starter_data::load_all_starter_data(pool, player_id)
            .await
            .unwrap();
        ctx.player_mut().unwrap().state.last_daily_reset_time = Some(previous_day);
        let episode = configs::get().episode.get(60106).unwrap();
        let chapter_type = dungeon::entry::analysis_chapter_type(episode.chapter_id).unwrap();
        sqlx::query(
            "INSERT INTO user_chapter_type_nums
             (user_id, chapter_type, today_pass_num, today_total_num, last_reset_date)
             VALUES (?, ?, 2, 2, ?)",
        )
        .bind(player_id)
        .bind(chapter_type)
        .bind(previous_day)
        .execute(pool)
        .await
        .unwrap();
        let mut active = ActiveBattle {
            chapter_id: episode.chapter_id,
            episode_id: episode.id,
            battle_id: episode.battle_id,
            multiplication: Some(4),
            start_request: Some(StartDungeonRequest::default()),
            ..Default::default()
        };
        active
            .activate(pool, player_id, &Default::default())
            .await
            .unwrap();
        if reset_before_clear {
            reconcile_analysis_day(&mut ctx, episode.chapter_id)
                .await
                .unwrap();
        }
        let settlement = settle_dungeon_victory(&mut ctx, player_id, &active)
            .await
            .unwrap();
        let [daily] = settlement.dungeon_update.chapter_type_nums.as_slice() else {
            panic!("expected the shared daily counter");
        };
        assert_eq!(daily.today_pass_num, Some(4));
        reconcile_analysis_day(&mut ctx, episode.chapter_id)
            .await
            .unwrap();
        let mut tx = pool.begin().await.unwrap();
        let cost = dungeon::entry::cost(&mut tx, player_id, episode, 4)
            .await
            .unwrap();
        assert_eq!(cost.currencies, [(4, 100)]);
    }
}

#[tokio::test]
async fn start_dungeon_restart_replaces_active_fight_and_records_star_zero_once() {
    let player_id = 910;
    let (mut ctx, mut packets) = test_context(player_id).await;
    database::db::starter_data::load_all_starter_data(ctx.state.db, player_id)
        .await
        .unwrap();
    logic::dungeon::DungeonManager::new(player_id)
        .unlock_chapter(ctx.state.db, 101)
        .await
        .unwrap();
    sqlx::query("UPDATE currencies SET quantity = 100 WHERE user_id = ? AND currency_id = 4")
        .bind(player_id)
        .execute(ctx.state.db)
        .await
        .unwrap();
    database::models::game::heros::UserHeroModel::new(player_id, ctx.state.db.clone())
        .create_hero(3023)
        .await
        .unwrap();
    let hero_list: Vec<i64> =
        sqlx::query_scalar("SELECT uid FROM heroes WHERE user_id = ? ORDER BY uid LIMIT 4")
            .bind(player_id)
            .fetch_all(ctx.state.db)
            .await
            .unwrap();
    let request = StartDungeonRequest {
        chapter_id: Some(401),
        episode_id: Some(40101),
        fight_group: Some(sonettobuf::FightGroup {
            hero_list,
            cloth_id: Some(1),
            ..Default::default()
        }),
        multiplication: Some(1),
        is_restart: Some(false),
        ..Default::default()
    };
    let mut data = Vec::new();
    request.encode(&mut data).unwrap();
    on_start_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 1,
            data: data.clone(),
        },
    )
    .await
    .unwrap();

    let mut saw_zero_star_push = false;
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push {
            cmd_id: CmdId::DungeonUpdatePushCmd,
            body,
            ..
        } = packet
        {
            let push = sonettobuf::DungeonUpdatePush::decode(&*body).unwrap();
            assert_eq!(push.dungeon_info.and_then(|info| info.star), Some(0));
            saw_zero_star_push = true;
        }
    }
    assert!(saw_zero_star_push);
    let first_fight_id = ctx
        .player()
        .unwrap()
        .battle
        .active_snapshot()
        .unwrap()
        .fight_id
        .unwrap();
    let stamina: i32 =
        sqlx::query_scalar("SELECT quantity FROM currencies WHERE user_id = ? AND currency_id = 4")
            .bind(player_id)
            .fetch_one(ctx.state.db)
            .await
            .unwrap();
    assert_eq!(stamina, 100);

    // Non-restart reuses the same active fight.
    on_start_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 2,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 2,
            data,
        },
    )
    .await
    .unwrap();
    while packets.try_recv().is_ok() {}
    assert_eq!(
        ctx.player()
            .unwrap()
            .battle
            .active_snapshot()
            .unwrap()
            .fight_id,
        Some(first_fight_id)
    );

    // Restart finishes the old fight and allocates a new active fight without double-charging.
    let mut restart_request = request;
    restart_request.is_restart = Some(true);
    let mut restart_data = Vec::new();
    restart_request.encode(&mut restart_data).unwrap();
    on_start_dungeon(
        &mut ctx,
        ClientPacket {
            sequence: 3,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 3,
            data: restart_data,
        },
    )
    .await
    .unwrap();
    while let Ok(packet) = packets.try_recv() {
        if let CommandPacket::Push { cmd_id, .. } = packet {
            assert_ne!(cmd_id, CmdId::DungeonUpdatePushCmd);
        }
    }
    let second_fight_id = ctx
        .player()
        .unwrap()
        .battle
        .active_snapshot()
        .unwrap()
        .fight_id
        .unwrap();
    assert_ne!(second_fight_id, first_fight_id);
    let stamina_after_restart: i32 =
        sqlx::query_scalar("SELECT quantity FROM currencies WHERE user_id = ? AND currency_id = 4")
            .bind(player_id)
            .fetch_one(ctx.state.db)
            .await
            .unwrap();
    assert_eq!(stamina_after_restart, 100);
}

#[tokio::test]
async fn cover_dungeon_record_prompts_even_on_faster_clear_and_requires_two_stars() {
    let player_id = 911;
    let (ctx, _packets) = test_context(player_id).await;
    database::db::starter_data::load_all_starter_data(ctx.state.db, player_id)
        .await
        .unwrap();
    database::models::game::heros::UserHeroModel::new(player_id, ctx.state.db.clone())
        .create_hero(3023)
        .await
        .unwrap();
    let hero_uid: i64 = sqlx::query_scalar("SELECT uid FROM heroes WHERE user_id = ? LIMIT 1")
        .bind(player_id)
        .fetch_one(ctx.state.db)
        .await
        .unwrap();
    let episode = configs::get().episode.get(10101).unwrap();
    let active = ActiveBattle {
        chapter_id: episode.chapter_id,
        episode_id: episode.id,
        battle_id: episode.battle_id,
        fight_group: Some(sonettobuf::FightGroup {
            hero_list: vec![hero_uid],
            cloth_id: Some(1),
            ..Default::default()
        }),
        seed: 12345,
        ..Default::default()
    };

    // 1-star clears never save or prompt for records.
    let one_star = dungeon::prepare_dungeon_record(ctx.state.db, player_id, &active, 1, 3)
        .await
        .unwrap();
    assert!(!one_star.can_update);
    assert!(one_star.pending.is_none());

    // First 2-star clear auto-saves with old_round = 0, new_round = 0.
    let fight_id = database::db::game::battle::create_fight_instance(
        ctx.state.db,
        database::db::game::battle::NewFightInstance {
            user_id: player_id,
            episode_id: episode.id,
            battle_id: episode.battle_id,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();
    let mut first_active = active.clone();
    first_active.fight_id = Some(fight_id);
    let first_record =
        dungeon::prepare_dungeon_record(ctx.state.db, player_id, &first_active, 2, 3)
            .await
            .unwrap();
    assert!(!first_record.can_update);
    assert_eq!((first_record.old_round, first_record.new_round), (0, 0));
    let settlement = dungeon::settle_active(
        ctx.state.db,
        player_id,
        &first_active,
        dungeon::DungeonCompletion {
            star: 2,
            total_round: 3,
            multiplier: 1,
            fight_group: first_active.fight_group.as_ref(),
        },
        &first_record,
    )
    .await
    .unwrap();
    assert_eq!(settlement.end_dungeon.update_dungeon_record, Some(true));
    assert_eq!(
        settlement.end_dungeon.can_update_dungeon_record,
        Some(false)
    );

    // A faster subsequent 2-star clear prompts instead of auto-overwriting.
    let faster = dungeon::prepare_dungeon_record(ctx.state.db, player_id, &active, 2, 2)
        .await
        .unwrap();
    assert!(faster.can_update);
    assert_eq!((faster.old_round, faster.new_round), (3, 2));
    assert!(faster.pending.is_some());
    assert_eq!(
        database::db::game::dungeons::dungeon_record_round(ctx.state.db, player_id, episode.id)
            .await
            .unwrap(),
        Some(3)
    );
    assert!(
        dungeon::cover_dungeon_record(ctx.state.db, player_id, faster.pending, true)
            .await
            .unwrap()
    );
    assert_eq!(
        database::db::game::dungeons::dungeon_record_round(ctx.state.db, player_id, episode.id)
            .await
            .unwrap(),
        Some(2)
    );
}

#[tokio::test]
async fn multiplier_scales_dungeon_pass_and_kill_enemy_tasks() {
    let player_id = 912;
    let (mut ctx, _packets) = test_context(player_id).await;
    let episode = configs::get().episode.get(60107).unwrap();
    let mut settlement = empty_settlement();
    settlement.kill_count = 5;
    settlement.multiplier = 4;

    send_completed_dungeon(
        &mut ctx,
        player_id,
        episode.chapter_id,
        episode.id,
        settlement,
    )
    .await
    .unwrap();

    let task = database::db::game::tasks::get_by_id(ctx.state.db, player_id, 790006)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(task.progress, 20);
}
