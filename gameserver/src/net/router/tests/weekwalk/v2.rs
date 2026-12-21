use super::*;
use sonettobuf::{
    EndFightRequest, StartDungeonReply, StartDungeonRequest, UpdateTaskPush,
    WeekwalkVer2FightSettlePush, WeekwalkVer2GetInfoReply, WeekwalkVer2GetInfoRequest,
    WeekwalkVer2GetSettleInfoReply, WeekwalkVer2GetSettleInfoRequest,
    WeekwalkVer2HeroRecommendReply, WeekwalkVer2HeroRecommendRequest, WeekwalkVer2InfoUpdatePush,
    WeekwalkVer2MarkPopRuleReply, WeekwalkVer2MarkPopRuleRequest, WeekwalkVer2ResetLayerReply,
    WeekwalkVer2ResetLayerRequest,
};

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
        cmd_id: CmdId::UpdateAchievementPushCmd,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("Lucidscape victory did not push achievement progress");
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
