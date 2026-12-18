use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
    types::material_get_approach::MaterialGetApproach,
    util::push,
};
use prost::Message;
use sonettobuf::{Act246ScratchRequest, CmdId, GetAct246InfoRequest};

pub async fn on_get_act246_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = GetAct246InfoRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let reply = ctx
        .player()?
        .activity
        .act246_info(ctx.state.db, activity_id)
        .await?;

    ctx.send_reply(CmdId::GetAct246InfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act246_scratch(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = Act246ScratchRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let card_id = msg.card_id.ok_or(AppError::InvalidRequest)?;
    let index = msg.index.ok_or(AppError::InvalidRequest)?;

    let result = ctx
        .player()?
        .activity
        .act246_scratch(ctx.state.db, activity_id, card_id, index)
        .await?;

    push::send_applied_reward_pushes(
        ctx,
        player_id,
        result.rewards,
        result.material_changes,
        Some(MaterialGetApproach::Activity),
    )
    .await?;
    ctx.send_reply(CmdId::Act246ScratchCmd, result.reply, 0, req.up_tag)
        .await
}
