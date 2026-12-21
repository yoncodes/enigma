use super::*;
use sonettobuf::{
    BeforeStartWeekwalkBattleReply, BeforeStartWeekwalkBattleRequest,
    ChangeWeekwalkHeroGroupSelectReply, ChangeWeekwalkHeroGroupSelectRequest, EndDungeonPush,
    EndDungeonReply, EndDungeonRequest, EndFightReply, EndFightRequest, Fight, FightEntityInfo,
    FightTeam, GetWeekwalkInfoReply, GetWeekwalkInfoRequest, MarkPopDeepRuleReply,
    MarkPopDeepRuleRequest, MarkShowBuffReply, MarkShowBuffRequest, ResetLayerReply,
    ResetLayerRequest, SelectNotCdHeroReply, SelectNotCdHeroRequest, StartDungeonReply,
    StartDungeonRequest, UpdateTaskPush, WeekwalkDialogHistoryReply, WeekwalkDialogHistoryRequest,
    WeekwalkDialogReply, WeekwalkDialogRequest, WeekwalkGeneralReply, WeekwalkGeneralRequest,
    WeekwalkHeroRecommendReply, WeekwalkHeroRecommendRequest, WeekwalkInfoUpdatePush,
    WeekwalkVer2FightSettlePush, WeekwalkVer2GetInfoReply, WeekwalkVer2GetInfoRequest,
    WeekwalkVer2GetSettleInfoReply, WeekwalkVer2GetSettleInfoRequest,
    WeekwalkVer2HeroRecommendReply, WeekwalkVer2HeroRecommendRequest, WeekwalkVer2InfoUpdatePush,
    WeekwalkVer2MarkPopRuleReply, WeekwalkVer2MarkPopRuleRequest, WeekwalkVer2ResetLayerReply,
    WeekwalkVer2ResetLayerRequest,
};

fn victory_runtime(battle_id: i32) -> ::battle::Battle {
    let wave = i32::try_from(
        configs::get()
            .battle
            .get(battle_id)
            .unwrap()
            .monster_group_ids
            .split('#')
            .count(),
    )
    .unwrap();
    ::battle::tooling::unstarted_battle(
        ::battle::catalog::BattleCatalog::new(configs::get()),
        Fight {
            version: Some(6),
            battle_id: Some(battle_id),
            cur_round: Some(1),
            cur_wave: Some(wave),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        },
    )
    .unwrap()
}

#[tokio::test]
async fn weekwalk_info_routes_into_a_valid_prebattle_selection() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 920;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'weekwalk-route', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    let hero_list: Vec<i64> =
        sqlx::query_scalar("SELECT uid FROM heroes WHERE user_id = ? ORDER BY uid LIMIT 4")
            .bind(player_id)
            .fetch_all(&pool)
            .await
            .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(8);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let mut data = Vec::new();
    GetWeekwalkInfoRequest {}.encode(&mut data).unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::GetWeekwalkInfoCmd as i16,
            up_tag: 51,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::GetWeekwalkInfoCmd,
        body,
        result_code: 0,
        up_tag: 51,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk info did not reach its handler");
    };
    let info = GetWeekwalkInfoReply::decode(&*body).unwrap().info.unwrap();
    assert_eq!(
        info.issue_id,
        configs::get()
            .weekwalk
            .iter()
            .filter(|map| map.issue_id > 0 && map.fight_id_front > 0 && map.fight_id_rear > 0)
            .map(|map| map.issue_id)
            .max()
    );
    assert_eq!(info.max_layer, Some(1));
    assert_eq!(
        info.end_time.unwrap() - info.time.unwrap(),
        30 * 24 * 60 * 60
    );
    let map = info.map_info.first().unwrap();
    let element = map.element_infos.first().unwrap();
    let element_id = element.element_id.unwrap();
    assert_eq!(element.visible, Some(true));
    assert_eq!(map.id, Some(101));
    assert_eq!(map.element_infos.len(), 5);
    assert_eq!(map.battle_infos.len(), 5);
    let expected_battle = map
        .battle_infos
        .iter()
        .find(|battle| battle.element_id == Some(element_id))
        .unwrap()
        .battle_id
        .unwrap();
    assert!(
        ctx.player()
            .unwrap()
            .weekwalk
            .dialog(ctx.state.db, map.id.unwrap(), element_id, i32::MAX,)
            .await
            .is_err()
    );

    let history = vec!["id#101121".to_string()];
    let mut data = Vec::new();
    WeekwalkDialogHistoryRequest {
        element_id: Some(element_id),
        historylist: history.clone(),
        layer_id: map.id,
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 2,
            cmd_id: CmdId::WeekwalkDialogHistoryCmd as i16,
            up_tag: 52,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkDialogHistoryCmd,
        body,
        result_code: 0,
        up_tag: 52,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk dialog history did not reach its handler");
    };
    assert_eq!(
        WeekwalkDialogHistoryReply::decode(&*body)
            .unwrap()
            .historylist,
        history
    );
    let (_, stored_maps) = database::db::game::weekwalk::get_weekwalk_info(ctx.state.db, player_id)
        .await
        .unwrap();
    assert_eq!(stored_maps[0].element_infos[0].historylist, history);

    let mut data = Vec::new();
    WeekwalkDialogRequest {
        element_id: Some(element_id),
        option: Some(0),
        layer_id: map.id,
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 3,
            cmd_id: CmdId::WeekwalkDialogCmd as i16,
            up_tag: 53,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkDialogCmd,
        body,
        result_code: 0,
        up_tag: 53,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk dialog did not reach its handler");
    };
    assert_eq!(
        WeekwalkDialogReply::decode(&*body).unwrap().element_id,
        Some(element_id)
    );
    let CommandPacket::Push {
        cmd_id: CmdId::WeekwalkInfoUpdatePushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk dialog did not project its state transition");
    };

    let mut data = Vec::new();
    BeforeStartWeekwalkBattleRequest {
        element_id: Some(element_id),
        layer_id: map.id,
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 4,
            cmd_id: CmdId::BeforeStartWeekwalkBattleCmd as i16,
            up_tag: 54,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::BeforeStartWeekwalkBattleCmd,
        body,
        result_code: 0,
        up_tag: 54,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk prebattle selection did not reach its handler");
    };
    let reply = BeforeStartWeekwalkBattleReply::decode(&*body).unwrap();
    assert_eq!(reply.element_id, Some(element_id));
    assert_eq!(reply.layer_id, map.id);
    assert_eq!(
        ctx.player().unwrap().weekwalk.selected_battle().unwrap(),
        logic::weekwalk::WeekwalkBattleContext {
            map_id: map.id.unwrap(),
            element_id,
            battle_id: expected_battle,
        }
    );

    let mut data = Vec::new();
    StartDungeonRequest {
        chapter_id: Some(901),
        episode_id: Some(90101),
        fight_group: Some(sonettobuf::FightGroup {
            hero_list,
            ..Default::default()
        }),
        multiplication: Some(1),
        ..Default::default()
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 5,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 55,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::StartDungeonCmd,
        body,
        result_code: 0,
        up_tag: 55,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk start did not reach the dungeon handler");
    };
    assert!(StartDungeonReply::decode(&*body).unwrap().fight.is_some());
    let CommandPacket::Push {
        cmd_id: CmdId::CardInfoPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk start did not project its cards");
    };
    let active = ctx.player().unwrap().battle.active_snapshot().unwrap();
    assert_eq!(active.battle_id, expected_battle);
    assert_eq!(
        active.weekwalk_context,
        Some(logic::weekwalk::WeekwalkBattleContext {
            map_id: map.id.unwrap(),
            element_id,
            battle_id: expected_battle,
        })
    );
    assert!(ctx.player().unwrap().weekwalk.selected_battle().is_err());
    assert!(ctx.player().unwrap().battle.has_active());
}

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
async fn weekwalk_group_selection_routes_and_persists() {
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
         VALUES (?, 'weekwalk-group', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(1);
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
    let battle_id = map.battle_infos[0].battle_id.unwrap();

    let mut data = Vec::new();
    ChangeWeekwalkHeroGroupSelectRequest {
        layer_id: map.id,
        battle_id: Some(battle_id),
        select: Some(1),
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::ChangeWeekwalkHeroGroupSelectCmd as i16,
            up_tag: 52,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::ChangeWeekwalkHeroGroupSelectCmd,
        body,
        result_code: 0,
        up_tag: 52,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Weekwalk group selection did not reach its handler");
    };
    let reply = ChangeWeekwalkHeroGroupSelectReply::decode(&*body).unwrap();
    assert_eq!(
        (reply.layer_id, reply.battle_id, reply.select),
        (map.id, Some(battle_id), Some(1))
    );
    let (_, maps) = database::db::game::weekwalk::get_weekwalk_info(ctx.state.db, player_id)
        .await
        .unwrap();
    assert_eq!(maps[0].battle_infos[0].hero_group_select, Some(1));
    assert!(
        ctx.player()
            .unwrap()
            .weekwalk
            .change_group_selection(ctx.state.db, map.id.unwrap(), battle_id, i32::MAX)
            .await
            .is_err()
    );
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

#[tokio::test]
async fn weekwalk_v2_acknowledgement_clears_the_saved_notice() {
    let data = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/excel2json");
    let _ = config::init(data.to_str().unwrap());
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (1, 'test', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_weekwalk_v2_prev_settle (user_id, max_battle_id, show) VALUES (1, 42, 1)",
    )
    .execute(&db)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(db, configs::get())));
    let (outbound, mut packets) = mpsc::channel(2);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(1, PlayerState::new(1, 0)));

    let request = ClientPacket {
        sequence: 1,
        cmd_id: CmdId::WeekwalkVer2MarkPreSettleCmd as i16,
        up_tag: 52,
        data: Vec::new(),
    };
    dispatch_command(&mut ctx, request.encode()).await.unwrap();
    assert!(matches!(packets.try_recv().unwrap(), CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkVer2MarkPreSettleCmd, result_code: 0, up_tag: 52, body, ..
    } if body.is_empty()));
    assert!(packets.try_recv().is_err());

    let previous = database::db::game::weekwalk_v2::get_weekwalk_v2_info(state.db, 1)
        .await
        .unwrap()
        .prev_settle
        .unwrap();
    assert_eq!(previous.show, Some(false));
    assert_eq!(previous.max_battle_id, Some(42));
}

#[tokio::test]
async fn weekwalk_reset_buff_deep_rule_revive_general_and_recommend_route_cleanly() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 924;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'weekwalk-ops', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(16);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    // Initialize Weekwalk cycle and mark show_buff + deep_rule true
    let info = ctx
        .player()
        .unwrap()
        .weekwalk
        .info(ctx.state.db)
        .await
        .unwrap()
        .info
        .unwrap();
    let map_id = info.map_info[0].id.unwrap();
    sqlx::query("UPDATE user_weekwalk_info SET is_pop_deep_rule = TRUE WHERE user_id = ?")
        .bind(player_id)
        .execute(ctx.state.db)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE user_weekwalk_maps SET is_show_buff = TRUE WHERE user_id = ? AND map_id = ?",
    )
    .bind(player_id)
    .bind(map_id)
    .execute(ctx.state.db)
    .await
    .unwrap();

    // MarkShowBuffCmd
    let mut data = Vec::new();
    MarkShowBuffRequest {
        layer_id: Some(map_id),
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::MarkShowBuffCmd as i16,
            up_tag: 1,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::MarkShowBuffCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("MarkShowBuff did not reply");
    };
    assert_eq!(
        MarkShowBuffReply::decode(&*body).unwrap().layer_id,
        Some(map_id)
    );

    // MarkPopDeepRuleCmd
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 2,
            cmd_id: CmdId::MarkPopDeepRuleCmd as i16,
            up_tag: 2,
            data: MarkPopDeepRuleRequest {}.encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::MarkPopDeepRuleCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("MarkPopDeepRule did not reply");
    };
    MarkPopDeepRuleReply::decode(&*body).unwrap();
    let (stored_info, stored_maps) =
        database::db::game::weekwalk::get_weekwalk_info(ctx.state.db, player_id)
            .await
            .unwrap();
    assert!(!stored_info.is_pop_deep_rule);
    assert_eq!(stored_maps[0].is_show_buff, Some(false));

    // WeekwalkGeneralCmd (type=2 audio element 10134)
    let mut data = Vec::new();
    WeekwalkGeneralRequest {
        element_id: Some(10134),
        layer_id: Some(map_id),
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 3,
            cmd_id: CmdId::WeekwalkGeneralCmd as i16,
            up_tag: 3,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkGeneralCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkGeneral did not reply");
    };
    assert_eq!(
        WeekwalkGeneralReply::decode(&*body).unwrap().element_id,
        Some(10134)
    );

    // WeekwalkHeroRecommendCmd
    let mut data = Vec::new();
    WeekwalkHeroRecommendRequest {
        element_id: info.map_info[0].element_infos[0].element_id,
        layer_id: Some(map_id),
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 4,
            cmd_id: CmdId::WeekwalkHeroRecommendCmd as i16,
            up_tag: 4,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkHeroRecommendCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkHeroRecommend did not reply");
    };
    assert!(
        WeekwalkHeroRecommendReply::decode(&*body)
            .unwrap()
            .racommends
            .is_empty()
    );

    // ResetLayerCmd
    let mut data = Vec::new();
    ResetLayerRequest {
        layer_id: Some(map_id),
        battle_id: Some(0),
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 5,
            cmd_id: CmdId::ResetLayerCmd as i16,
            up_tag: 5,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::ResetLayerCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("ResetLayer did not reply");
    };
    assert!(ResetLayerReply::decode(&*body).unwrap().info.is_some());

    // SelectNotCdHeroCmd on map 201 (not_cd_hero_count = 2)
    sqlx::query(
        "INSERT INTO user_weekwalk_maps (user_id, map_id, scene_id, is_show_select_cd)
         VALUES (?, 201, 201, TRUE)",
    )
    .bind(player_id)
    .execute(ctx.state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_weekwalk_heroes (user_id, map_id, hero_id, cd)
         VALUES (?, 201, 3001, 1), (?, 201, 3002, 1)",
    )
    .bind(player_id)
    .bind(player_id)
    .execute(ctx.state.db)
    .await
    .unwrap();
    let mut data = Vec::new();
    SelectNotCdHeroRequest {
        layer_id: Some(201),
        hero_id: vec![3001],
    }
    .encode(&mut data)
    .unwrap();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 6,
            cmd_id: CmdId::SelectNotCdHeroCmd as i16,
            up_tag: 6,
            data,
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::SelectNotCdHeroCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("SelectNotCdHero did not reply");
    };
    let revive = SelectNotCdHeroReply::decode(&*body).unwrap();
    assert_eq!(revive.layer_id, Some(201));
    assert_eq!(revive.hero_id, vec![3001]);
    assert_eq!(
        database::db::game::weekwalk::hero_ids_in_cd(ctx.state.db, player_id, 201)
            .await
            .unwrap(),
        vec![3002]
    );
}

#[tokio::test]
async fn weekwalk_v2_start_settle_reset_pop_rule_and_recommend_route_end_to_end() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 925;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'weekwalk-v2-route', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    let hero_list: Vec<i64> =
        sqlx::query_scalar("SELECT uid FROM heroes WHERE user_id = ? ORDER BY uid LIMIT 4")
            .bind(player_id)
            .fetch_all(&pool)
            .await
            .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(16);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    // Get Lucidscape info for the active season
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 1,
            cmd_id: CmdId::WeekwalkVer2GetInfoCmd as i16,
            up_tag: 1,
            data: WeekwalkVer2GetInfoRequest {}.encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkVer2GetInfoCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkVer2GetInfo did not reply");
    };
    let info = WeekwalkVer2GetInfoReply::decode(&*body)
        .unwrap()
        .info
        .unwrap();
    let time_id = info.time_id.unwrap();
    let layer = &info.layer_infos[0];
    let layer_id = layer.id.unwrap();
    let front_battle_id = layer.battle_infos[0].battle_id.unwrap();
    let front_element_id = layer.battle_infos[0].element_id.unwrap();
    let first_skill_id: i32 = configs::get()
        .weekwalk_ver2_time
        .iter()
        .find(|row| row.time_id == time_id)
        .unwrap()
        .optional_skills
        .split('#')
        .next()
        .unwrap()
        .parse()
        .unwrap();

    // Start Lucidscape battle with chosen skill
    let params = serde_json::json!({
        "chooseSkillIds": [first_skill_id],
        "layerId": layer_id,
        "elementId": front_element_id,
    })
    .to_string();
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 2,
            cmd_id: CmdId::StartDungeonCmd as i16,
            up_tag: 2,
            data: StartDungeonRequest {
                chapter_id: Some(26001),
                episode_id: Some(2600101),
                fight_group: Some(sonettobuf::FightGroup {
                    hero_list,
                    ..Default::default()
                }),
                multiplication: Some(1),
                params: Some(params),
                ..Default::default()
            }
            .encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::StartDungeonCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape StartDungeon did not reply");
    };
    let start = StartDungeonReply::decode(&*body).unwrap();
    let fight = start.fight.unwrap();
    assert_eq!(fight.battle_id, Some(front_battle_id));
    assert!(!fight.fight_task_box.as_ref().unwrap().tasks.is_empty());
    assert!(fight.custom_data.iter().any(|entry| {
        entry.r#type == Some(sonettobuf::custom_data::CustomDataType::WeekwalkVer2 as i32)
    }));
    let CommandPacket::Push {
        cmd_id: CmdId::CardInfoPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape StartDungeon did not push cards");
    };

    // Replace active runtime with a victory runtime carrying all completed cup tasks for this battle
    let active_before = ctx.player().unwrap().battle.active_snapshot().unwrap();
    let fight_id = active_before.fight_id.unwrap();
    let context = active_before.weekwalk_v2_context.clone().unwrap();
    let cup_task_ids: Vec<i32> = configs::get()
        .weekwalk_ver2_cup
        .iter()
        .filter(|cup| cup.layer_id == layer_id && cup.fight_type == 1)
        .flat_map(|cup| {
            cup.cup_task
                .split('|')
                .filter_map(|part| part.split_once('#')?.1.parse::<i32>().ok())
        })
        .collect();
    let finished_tasks = cup_task_ids
        .into_iter()
        .map(|task_id| {
            let max_progress = configs::get()
                .fight_task
                .get(task_id)
                .unwrap()
                .sys_param1
                .parse::<i32>()
                .unwrap();
            sonettobuf::FightTask {
                task_id: Some(task_id),
                status: Some(3),
                values: vec![sonettobuf::FightTaskValue {
                    index: Some(1),
                    progress: Some(max_progress),
                    max_progress: Some(max_progress),
                    finished: Some(true),
                }],
            }
        })
        .collect();
    let battle_cfg = configs::get().battle.get(front_battle_id).unwrap();
    let wave = i32::try_from(battle_cfg.monster_group_ids.split('#').count()).unwrap();
    let win_target_model = battle_cfg
        .win_condition
        .split('#')
        .nth(1)
        .and_then(|value| value.parse::<i32>().ok());
    let runtime = ::battle::tooling::unstarted_battle(
        ::battle::catalog::BattleCatalog::new(configs::get()),
        Fight {
            version: Some(7),
            battle_id: Some(front_battle_id),
            cur_round: Some(1),
            cur_wave: Some(wave),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(1),
                    model_id: Some(3001),
                    current_hp: Some(100),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    model_id: win_target_model,
                    current_hp: Some(0),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            fight_task_box: Some(sonettobuf::FightTaskBox {
                tasks: finished_tasks,
            }),
            ..Default::default()
        },
    )
    .unwrap();
    ctx.player_mut()
        .unwrap()
        .battle
        .restore_active(crate::player::battle::ActiveBattle {
            chapter_id: 26001,
            episode_id: 2600101,
            battle_id: front_battle_id,
            fight_id: Some(fight_id),
            runtime,
            weekwalk_v2_context: Some(context),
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

    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 3,
            cmd_id: CmdId::FightEndFightCmd as i16,
            up_tag: 3,
            data: EndFightRequest {
                is_abort: Some(false),
            }
            .encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Push {
        cmd_id: CmdId::WeekwalkVer2FightSettlePushCmd,
        body,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not send fight settle push");
    };
    let settle_push = WeekwalkVer2FightSettlePush::decode(&*body).unwrap();
    assert_eq!(settle_push.result, Some(1));
    assert_eq!(settle_push.cup_infos.len(), 3);
    assert!(
        settle_push
            .cup_infos
            .iter()
            .any(|cup| cup.result == Some(4))
    );

    let CommandPacket::Push {
        cmd_id: CmdId::UpdateTaskPushCmd,
        body,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not update tasks");
    };
    let task_push = UpdateTaskPush::decode(&*body).unwrap();
    assert!(
        task_push
            .task_info
            .iter()
            .any(|task| task.r#type == Some(54) && task.id == 2610004 && task.has_finished)
    );

    let CommandPacket::Push {
        cmd_id: CmdId::WeekwalkVer2InfoUpdatePushCmd,
        body,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not push updated info");
    };
    let updated = WeekwalkVer2InfoUpdatePush::decode(&*body)
        .unwrap()
        .info
        .unwrap();
    assert_eq!(updated.layer_infos[0].battle_infos[0].status, Some(1));
    assert_eq!(updated.layer_infos[0].battle_infos[0].hero_ids, vec![3001]);
    assert_eq!(
        updated.layer_infos[0].battle_infos[0].choose_skill_ids,
        vec![first_skill_id]
    );
    assert_eq!(updated.layer_infos[0].element_infos[1].visible, Some(true));

    let CommandPacket::Push {
        cmd_id: CmdId::DungeonEndDungeonPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not push EndDungeon");
    };
    let CommandPacket::Push {
        cmd_id: CmdId::FightEndFightPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not push EndFight");
    };
    let CommandPacket::Reply {
        cmd_id: CmdId::FightEndFightCmd,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not reply");
    };

    // WeekwalkVer2MarkPopRuleCmd
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 4,
            cmd_id: CmdId::WeekwalkVer2MarkPopRuleCmd as i16,
            up_tag: 4,
            data: WeekwalkVer2MarkPopRuleRequest {}.encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkVer2MarkPopRuleCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkVer2MarkPopRule did not reply");
    };
    WeekwalkVer2MarkPopRuleReply::decode(&*body).unwrap();

    // WeekwalkVer2GetSettleInfoCmd
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 5,
            cmd_id: CmdId::WeekwalkVer2GetSettleInfoCmd as i16,
            up_tag: 5,
            data: WeekwalkVer2GetSettleInfoRequest {}.encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkVer2GetSettleInfoCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkVer2GetSettleInfo did not reply");
    };
    let settle = WeekwalkVer2GetSettleInfoReply::decode(&*body)
        .unwrap()
        .settle_info
        .unwrap();
    assert_eq!(settle.layer_infos.len(), 4);
    assert_eq!(settle.harm_hero.unwrap().hero_id, Some(3001));

    // WeekwalkVer2HeroRecommendCmd
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 6,
            cmd_id: CmdId::WeekwalkVer2HeroRecommendCmd as i16,
            up_tag: 6,
            data: WeekwalkVer2HeroRecommendRequest {
                element_id: Some(front_element_id),
                layer_id: Some(layer_id),
            }
            .encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkVer2HeroRecommendCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkVer2HeroRecommend did not reply");
    };
    assert!(
        WeekwalkVer2HeroRecommendReply::decode(&*body)
            .unwrap()
            .racommends
            .is_empty()
    );

    // WeekwalkVer2ResetLayerCmd
    dispatch_command(
        &mut ctx,
        ClientPacket {
            sequence: 7,
            cmd_id: CmdId::WeekwalkVer2ResetLayerCmd as i16,
            up_tag: 7,
            data: WeekwalkVer2ResetLayerRequest {
                layer_id: Some(layer_id),
                battle_id: Some(front_battle_id),
            }
            .encode_to_vec(),
        }
        .encode(),
    )
    .await
    .unwrap();
    let CommandPacket::Reply {
        cmd_id: CmdId::WeekwalkVer2ResetLayerCmd,
        body,
        result_code: 0,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("WeekwalkVer2ResetLayer did not reply");
    };
    let reset = WeekwalkVer2ResetLayerReply::decode(&*body)
        .unwrap()
        .layer_info
        .unwrap();
    assert_eq!(reset.id, Some(layer_id));
    assert_eq!(reset.battle_infos[0].status, Some(0));
    assert!(reset.battle_infos[0].hero_ids.is_empty());
}
