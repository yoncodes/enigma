use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
};
use prost::Message;
use sonettobuf::{
    AssistRecordGetDungeonRecordReply, AssistRecordGetDungeonRecordRequest,
    AssistRecordGetInfoReply, AssistRecordGetInfoRequest, AssistRecordInfo, CmdId,
};

pub async fn on_get_assist_bonus(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let reply = ctx.player()?.social.assist_bonus();

    ctx.send_reply(CmdId::GetAssistBonusCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_get_cloth_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let reply = ctx.player()?.profile.cloth_info(ctx.state.db).await?;

    ctx.send_reply(CmdId::GetClothInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_assist_record_get_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let _msg = AssistRecordGetInfoRequest::decode(&req.data[..])?;
    ctx.send_reply(
        CmdId::AssistRecordGetInfoCmd,
        AssistRecordGetInfoReply {
            record_info: Some(AssistRecordInfo {
                hero_stats: Vec::new(),
                dungeon_stats: Vec::new(),
            }),
        },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_assist_record_get_dungeon_record(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let _msg = AssistRecordGetDungeonRecordRequest::decode(&req.data[..])?;
    ctx.send_reply(
        CmdId::AssistRecordGetDungeonRecordCmd,
        AssistRecordGetDungeonRecordReply {
            records: Vec::new(),
        },
        0,
        req.up_tag,
    )
    .await
}
