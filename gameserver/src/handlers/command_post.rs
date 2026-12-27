use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
    types::{material_get_approach::MaterialGetApproach, red_dot_id::RedDotId},
    util::push,
};
use prost::Message;
use sonettobuf::{
    CmdId, CommandPostBonusAllRequest, CommandPostBonusRequest, CommandPostCharacterReadRequest,
    CommandPostDispatchRequest, CommandPostEventReadRequest, CommandPostPaperRequest,
    FinishCommandPostEventRequest, GetCommandPostInfoRequest,
};

pub async fn on_get_command_post_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    GetCommandPostInfoRequest::decode(&req.data[..])?;
    let reply = ctx.player()?.command_post.info(ctx.state.db).await?;

    ctx.send_reply(CmdId::GetCommandPostInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_command_post_character_read(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = CommandPostCharacterReadRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .command_post
        .read_character(ctx.state.db, msg.id)
        .await?;

    ctx.send_reply(CmdId::CommandPostCharacterReadCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_command_post_event_read(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = CommandPostEventReadRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .command_post
        .read_event(ctx.state.db, msg.id)
        .await?;

    ctx.send_reply(CmdId::CommandPostEventReadCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_command_post_bonus(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = CommandPostBonusRequest::decode(&req.data[..])?;
    let player_id = ctx.player()?.id;
    let claim = ctx
        .player()?
        .command_post
        .claim_bonus(ctx.state.db, msg.bonus_id)
        .await?;
    push::send_item_first_applied_reward_pushes(
        ctx,
        player_id,
        claim.rewards,
        claim.material_changes,
        Some(MaterialGetApproach::CommandStationPaperReward),
    )
    .await?;
    push::clear_red_dot_infos(ctx, RedDotId::CommandStationBonus.id()).await?;

    ctx.send_reply(CmdId::CommandPostBonusCmd, claim.reply, 0, req.up_tag)
        .await
}

pub async fn on_command_post_bonus_all(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    CommandPostBonusAllRequest::decode(&req.data[..])?;
    let player_id = ctx.player()?.id;
    let claim = ctx
        .player()?
        .command_post
        .claim_all_bonuses(ctx.state.db)
        .await?;
    push::send_item_first_applied_reward_pushes(
        ctx,
        player_id,
        claim.rewards,
        claim.material_changes,
        Some(MaterialGetApproach::CommandStationPaperReward),
    )
    .await?;
    push::clear_red_dot_infos(ctx, RedDotId::CommandStationBonus.id()).await?;

    ctx.send_reply(CmdId::CommandPostBonusAllCmd, claim.reply, 0, req.up_tag)
        .await
}

pub async fn on_command_post_paper(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    CommandPostPaperRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .command_post
        .compose_paper(ctx.state.db)
        .await?;

    ctx.send_reply(CmdId::CommandPostPaperCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_command_post_dispatch(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = CommandPostDispatchRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .command_post
        .dispatch(ctx.state.db, msg.event_id, msg.hero_ids)
        .await?;

    ctx.send_reply(CmdId::CommandPostDispatchCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_finish_command_post_event(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = FinishCommandPostEventRequest::decode(&req.data[..])?;
    let player_id = ctx.player()?.id;
    let claim = ctx
        .player()?
        .command_post
        .finish_event(ctx.state.db, msg.id)
        .await?;
    if !claim.material_changes.is_empty() {
        push::send_item_first_applied_reward_pushes(
            ctx,
            player_id,
            claim.rewards,
            claim.material_changes,
            Some(MaterialGetApproach::CommandStationEventReward),
        )
        .await?;
    }

    ctx.send_reply(CmdId::FinishCommandPostEventCmd, claim.reply, 0, req.up_tag)
        .await
}
