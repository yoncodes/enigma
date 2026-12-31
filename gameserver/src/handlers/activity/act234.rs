use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
    types::material_get_approach::MaterialGetApproach,
    util::push,
};
use prost::Message;
use sonettobuf::{
    Act234AcceptRewardRequest, Act234ExploreRequest, Act234FinishGameRequest, CmdId,
    Get234InfoRequest,
};

pub async fn on_get_234_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Get234InfoRequest::decode(&req.data[..])?;
    let db = ctx.state.db;
    let reply = ctx
        .player_mut()?
        .activity
        .act234_info(db, msg.activity_id)
        .await?;

    ctx.send_reply(CmdId::Get234InfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act234_finish_game(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act234FinishGameRequest::decode(&req.data[..])?;
    let db = ctx.state.db;
    let reply = ctx
        .player_mut()?
        .activity
        .finish_act234_game(db, msg.activity_id, msg.score, msg.game_record)
        .await?;

    ctx.send_reply(CmdId::Act234FinishGameCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act234_accept_reward(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = Act234AcceptRewardRequest::decode(&req.data[..])?;
    let db = ctx.state.db;
    let claim = ctx
        .player_mut()?
        .activity
        .accept_act234_reward(db, msg.activity_id)
        .await?;

    push::send_applied_reward_pushes(
        ctx,
        player_id,
        claim.rewards,
        claim.material_changes,
        Some(MaterialGetApproach::Activity),
    )
    .await?;

    ctx.send_reply(CmdId::Act234AcceptRewardCmd, claim.reply, 0, req.up_tag)
        .await
}

pub async fn on_act234_explore(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act234ExploreRequest::decode(&req.data[..])?;
    let reply = ctx
        .player_mut()?
        .activity
        .explore_act234(msg.activity_id)
        .await?;

    ctx.send_reply(CmdId::Act234ExploreCmd, reply, 0, req.up_tag)
        .await
}
