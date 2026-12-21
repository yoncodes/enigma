use super::*;
use sonettobuf::{
    BeforeStartWeekwalkBattleReply, BeforeStartWeekwalkBattleRequest,
    ChangeWeekwalkHeroGroupSelectReply, ChangeWeekwalkHeroGroupSelectRequest, GetWeekwalkInfoReply,
    GetWeekwalkInfoRequest, MarkPopDeepRuleReply, MarkPopDeepRuleRequest, MarkShowBuffReply,
    MarkShowBuffRequest, ResetLayerReply, ResetLayerRequest, SelectNotCdHeroReply,
    SelectNotCdHeroRequest, StartDungeonReply, StartDungeonRequest, WeekwalkDialogHistoryReply,
    WeekwalkDialogHistoryRequest, WeekwalkDialogReply, WeekwalkDialogRequest, WeekwalkGeneralReply,
    WeekwalkGeneralRequest, WeekwalkHeroRecommendReply, WeekwalkHeroRecommendRequest,
};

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
