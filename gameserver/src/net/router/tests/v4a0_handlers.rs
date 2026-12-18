use super::*;
use sonettobuf::{
    Act245GetInfoReply, Act245GetInfoRequest, Act245SummonReply, Act245SummonRequest,
    AssistRecordGetDungeonRecordReply, AssistRecordGetDungeonRecordRequest,
    AssistRecordGetInfoReply, AssistRecordGetInfoRequest, GetPayDiamondInfoReply,
    GetPayDiamondInfoRequest, MainSceneLoadCompleteReply, MainSceneLoadCompleteRequest,
    RoleBadgeGetInfoReply, RoleBadgeGetInfoRequest, RoleBadgeWear, RoleBadgeWearReply,
    RoleBadgeWearRequest,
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
    while let Ok(pkt) = packets.try_recv() {
        if let CommandPacket::Reply {
            cmd_id: CmdId::Act245GetInfoCmd,
            body,
            result_code: 0,
            up_tag: 21,
            ..
        } = pkt
        {
            let reply = Act245GetInfoReply::decode(&*body).unwrap();
            assert_eq!(reply.activity_id, Some(14021));
            got_info = true;
        }
    }
    assert!(got_info);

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
    while let Ok(pkt) = packets.try_recv() {
        match pkt {
            CommandPacket::Push {
                cmd_id: CmdId::CurrencyChangePushCmd,
                ..
            } => got_currency_push = true,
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
}
