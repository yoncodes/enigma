use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
    types::material_get_approach::MaterialGetApproach,
    util::push,
};
use prost::Message;
use sonettobuf::{Act245GetInfoRequest, Act245SummonRequest, CmdId};

pub async fn on_act245_get_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = Act245GetInfoRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act245_info(ctx.state.db, activity_id)
        .await?;

    if let Some(rewards) = result.rewards {
        push::send_applied_reward_pushes(
            ctx,
            player_id,
            rewards,
            result.material_changes,
            Some(MaterialGetApproach::Activity),
        )
        .await?;
    }
    ctx.send_reply(CmdId::Act245GetInfoCmd, result.reply, 0, req.up_tag)
        .await
}

pub async fn on_act245_summon(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = Act245SummonRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let count = msg.count.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act245_summon(ctx.state.db, activity_id, count)
        .await?;

    push::send_applied_reward_pushes(
        ctx,
        player_id,
        result.rewards,
        result.material_changes,
        Some(MaterialGetApproach::Activity),
    )
    .await?;
    ctx.send_reply(CmdId::Act245SummonCmd, result.reply, 0, req.up_tag)
        .await
}
