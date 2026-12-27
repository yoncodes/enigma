use super::*;
use sonettobuf::{
    Act245GetInfoReply, Act245GetInfoRequest, Act245SummonReply, Act245SummonRequest,
    AssistRecordGetDungeonRecordReply, AssistRecordGetDungeonRecordRequest,
    AssistRecordGetInfoReply, AssistRecordGetInfoRequest, EnterQteRoundReply, EnterQteRoundRequest,
    Fight, FightEntityInfo, FightQteInfo, FightTeam, GetPayDiamondInfoReply,
    GetPayDiamondInfoRequest, HeroAttribute, MainSceneLoadCompleteReply,
    MainSceneLoadCompleteRequest, RoleBadgeGetInfoReply, RoleBadgeGetInfoRequest, RoleBadgeWear,
    RoleBadgeWearReply, RoleBadgeWearRequest, StartDungeonRequest, UseQteSkillReply,
    UseQteSkillRequest,
};

async fn send_empty_or_msg<M: Message>(
    ctx: &mut ConnectionContext,
    sequence: i32,
    cmd_id: CmdId,
    up_tag: u8,
    msg: M,
) {
    let mut data = Vec::new();
    msg.encode(&mut data).unwrap();
    let packet = ClientPacket {
        sequence,
        cmd_id: cmd_id as i16,
        up_tag,
        data,
    }
    .encode();
    dispatch_command(ctx, packet).await.unwrap();
}

#[tokio::test]
async fn login_assist_and_role_badge_routes_work() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 4001;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'v4a0-route', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO heroes (
            uid, user_id, hero_id, create_time, level, exp, rank, breakthrough,
            skin, faith, active_skill_level, ex_skill_level, is_new, talent,
            default_equip_uid, duplicate_count, use_talent_template_id,
            destiny_rank, destiny_level, destiny_stone, red_dot, extra_str
         ) VALUES (901, ?, 3003, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, '')",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(16);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    send_empty_or_msg(
        &mut ctx,
        1,
        CmdId::MainSceneLoadCompleteCmd,
        10,
        MainSceneLoadCompleteRequest {},
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::MainSceneLoadCompleteCmd,
        body,
        result_code: 0,
        up_tag: 10,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected MainSceneLoadCompleteCmd reply");
    };
    MainSceneLoadCompleteReply::decode(&*body).unwrap();

    send_empty_or_msg(
        &mut ctx,
        2,
        CmdId::GetPayDiamondInfoCmd,
        11,
        GetPayDiamondInfoRequest {},
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::GetPayDiamondInfoCmd,
        body,
        result_code: 0,
        up_tag: 11,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected GetPayDiamondInfoCmd reply");
    };
    assert_eq!(
        GetPayDiamondInfoReply::decode(&*body).unwrap().pay_diamond,
        Some(0)
    );

    send_empty_or_msg(
        &mut ctx,
        3,
        CmdId::AssistRecordGetInfoCmd,
        12,
        AssistRecordGetInfoRequest {},
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::AssistRecordGetInfoCmd,
        body,
        result_code: 0,
        up_tag: 12,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected AssistRecordGetInfoCmd reply");
    };
    assert!(
        AssistRecordGetInfoReply::decode(&*body)
            .unwrap()
            .record_info
            .is_some()
    );

    send_empty_or_msg(
        &mut ctx,
        4,
        CmdId::AssistRecordGetDungeonRecordCmd,
        13,
        AssistRecordGetDungeonRecordRequest {},
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::AssistRecordGetDungeonRecordCmd,
        body,
        result_code: 0,
        up_tag: 13,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected AssistRecordGetDungeonRecordCmd reply");
    };
    assert!(
        AssistRecordGetDungeonRecordReply::decode(&*body)
            .unwrap()
            .records
            .is_empty()
    );

    send_empty_or_msg(
        &mut ctx,
        5,
        CmdId::RoleBadgeWearCmd,
        14,
        RoleBadgeWearRequest {
            hero_uid: Some(901),
            wear: Some(RoleBadgeWear {
                position: Some(1),
                badge_id: Some(10000201),
            }),
        },
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::RoleBadgeWearCmd,
        body,
        result_code: 0,
        up_tag: 14,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected RoleBadgeWearCmd reply");
    };
    assert_eq!(RoleBadgeWearReply::decode(&*body).unwrap().wears.len(), 1);

    send_empty_or_msg(
        &mut ctx,
        6,
        CmdId::RoleBadgeGetInfoCmd,
        15,
        RoleBadgeGetInfoRequest {},
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::RoleBadgeGetInfoCmd,
        body,
        result_code: 0,
        up_tag: 15,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected RoleBadgeGetInfoCmd reply");
    };
    assert_eq!(
        RoleBadgeGetInfoReply::decode(&*body)
            .unwrap()
            .info
            .unwrap()
            .records
            .len(),
        1
    );
}

#[tokio::test]
async fn act245_info_and_summon_routes_work() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 4002;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'act245-route', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(16);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    send_empty_or_msg(
        &mut ctx,
        1,
        CmdId::Act245GetInfoCmd,
        21,
        Act245GetInfoRequest {
            activity_id: Some(14021),
        },
    )
    .await;
    let mut got_info = false;
    let mut got_info_currency_push = false;
    let mut got_info_material_push = false;
    while let Ok(pkt) = packets.try_recv() {
        match pkt {
            CommandPacket::Push {
                cmd_id: CmdId::CurrencyChangePushCmd,
                ..
            } => got_info_currency_push = true,
            CommandPacket::Push {
                cmd_id: CmdId::MaterialChangePushCmd,
                ..
            } => got_info_material_push = true,
            CommandPacket::Reply {
                cmd_id: CmdId::Act245GetInfoCmd,
                body,
                result_code: 0,
                up_tag: 21,
                ..
            } => {
                let reply = Act245GetInfoReply::decode(&*body).unwrap();
                assert_eq!(reply.activity_id, Some(14021));
                got_info = true;
            }
            _ => {}
        }
    }
    assert!(got_info);
    assert!(got_info_currency_push);
    assert!(!got_info_material_push);

    send_empty_or_msg(
        &mut ctx,
        2,
        CmdId::Act245SummonCmd,
        22,
        Act245SummonRequest {
            activity_id: Some(14021),
            count: Some(1),
        },
    )
    .await;
    let mut got_summon = false;
    let mut got_currency_push = false;
    let mut got_summon_material_push = false;
    while let Ok(pkt) = packets.try_recv() {
        match pkt {
            CommandPacket::Push {
                cmd_id: CmdId::CurrencyChangePushCmd,
                ..
            } => got_currency_push = true,
            CommandPacket::Push {
                cmd_id: CmdId::MaterialChangePushCmd,
                ..
            } => got_summon_material_push = true,
            CommandPacket::Reply {
                cmd_id: CmdId::Act245SummonCmd,
                body,
                result_code: 0,
                up_tag: 22,
                ..
            } => {
                let reply = Act245SummonReply::decode(&*body).unwrap();
                assert_eq!(reply.activity_id, Some(14021));
                assert_eq!(reply.reward_ids.len(), 1);
                got_summon = true;
            }
            _ => {}
        }
    }
    assert!(got_summon);
    assert!(got_currency_push);
    assert!(!got_summon_material_push);
}

#[tokio::test]
async fn qte_round_and_skill_routes_dispatch_through_active_battle() {
    let data_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("data/excel2json");
    let _ = config::init(data_dir.to_str().unwrap());
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 4002;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (?, 'v4a0-qte-route', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    let fight_id = database::db::game::battle::create_fight_instance(
        &pool,
        database::db::game::battle::NewFightInstance {
            user_id: player_id,
            episode_id: 10101,
            battle_id: 10101,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();

    let state = Box::leak(Box::new(AppState::new(pool, configs::get())));
    let (outbound, mut packets) = mpsc::channel(16);
    let mut ctx = ConnectionContext::new(outbound, state);
    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

    let fight = Fight {
        version: Some(7),
        battle_id: Some(10101),
        cur_round: Some(1),
        cur_wave: Some(1),
        attacker: Some(FightTeam {
            qte_info: Some(FightQteInfo {
                max: Some(10),
                threshold: Some(6),
                status: Some(0),
                real_max: Some(15),
                r#type: vec![2; 6],
            }),
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3155),
                position: Some(1),
                entity_type: Some(1),
                current_hp: Some(10_000),
                qte_skill_group: Some(315501),
                passive_skill: vec![31551154, 31551155],
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                model_id: Some(10001),
                position: Some(1),
                entity_type: Some(2),
                current_hp: Some(50_000),
                attr: Some(HeroAttribute {
                    hp: Some(50_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let runtime = ::battle::tooling::unstarted_battle(
        ::battle::catalog::BattleCatalog::new(configs::get()),
        fight,
    )
    .unwrap();
    ctx.player_mut()
        .unwrap()
        .battle
        .restore_active(crate::player::battle::ActiveBattle {
            episode_id: 10101,
            battle_id: 10101,
            fight_id: Some(fight_id),
            runtime,
            start_request: Some(StartDungeonRequest {
                episode_id: Some(10101),
                ..Default::default()
            }),
            ..Default::default()
        });

    send_empty_or_msg(
        &mut ctx,
        1,
        CmdId::EnterQteRoundCmd,
        30,
        EnterQteRoundRequest {},
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::EnterQteRoundCmd,
        body,
        result_code: 0,
        up_tag: 30,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected EnterQteRoundReply");
    };
    let enter_reply = EnterQteRoundReply::decode(&*body).unwrap();
    assert_eq!(enter_reply.round.as_ref().unwrap().qte_total_hurt, Some(0));

    send_empty_or_msg(
        &mut ctx,
        2,
        CmdId::UseQteSkillCmd,
        31,
        UseQteSkillRequest {
            from_id: Some(10),
            to_id: Some(-1),
        },
    )
    .await;
    let CommandPacket::Reply {
        cmd_id: CmdId::UseQteSkillCmd,
        body,
        result_code: 0,
        up_tag: 31,
        ..
    } = packets.recv().await.unwrap()
    else {
        panic!("expected UseQteSkillReply");
    };
    let use_reply = UseQteSkillReply::decode(&*body).unwrap();
    assert!(
        use_reply
            .round
            .as_ref()
            .unwrap()
            .qte_total_hurt
            .unwrap_or_default()
            > 0
    );
}
