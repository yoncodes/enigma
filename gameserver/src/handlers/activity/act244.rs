use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
    types::material_get_approach::MaterialGetApproach,
    util::push,
};
use prost::Message;
use sonettobuf::{
    Act244ActiveTalentRequest, Act244ModifyTeamIndexRequest, Act244ModifyTeamRequest,
    Act244ReceiveChallengeBonusRequest, Act244ReceiveStarBonusRequest, Act244ResetTalentRequest,
    Act244SettleEpisodeRequest, Act244StartEpisodeRequest, Act244UpgradeHeroRequest, CmdId,
    GetAct244InfoRequest,
};

pub async fn on_get_act244_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = GetAct244InfoRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let reply = ctx
        .player()?
        .activity
        .act244_info(ctx.state.db, activity_id)
        .await?;
    ctx.send_reply(CmdId::GetAct244InfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_start_episode(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244StartEpisodeRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let episode_id = msg.episode_id.ok_or(AppError::InvalidRequest)?;
    let reply = ctx
        .player()?
        .activity
        .act244_start_episode(ctx.state.db, activity_id, episode_id)
        .await?;
    ctx.send_reply(CmdId::Act244StartEpisodeCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_settle_episode(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244SettleEpisodeRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let episode_id = msg.episode_id.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act244_settle_episode(
            ctx.state.db,
            activity_id,
            episode_id,
            msg.is_pass.unwrap_or(false),
            msg.stars,
            msg.score,
        )
        .await?;

    if let Some(ep_push) = result.episode_push {
        ctx.notify(CmdId::Act244EpisodePushCmd, ep_push).await?;
    }
    if let Some(item_push) = result.item_push {
        ctx.notify(CmdId::Act244ItemPushCmd, item_push).await?;
    }
    ctx.send_reply(CmdId::Act244SettleEpisodeCmd, result.reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_modify_team(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244ModifyTeamRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let team_index = msg.team_index.ok_or(AppError::InvalidRequest)?;
    let reply = ctx
        .player()?
        .activity
        .act244_modify_team(ctx.state.db, activity_id, team_index, msg.hero_ids)
        .await?;
    ctx.send_reply(CmdId::Act244ModifyTeamCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_modify_team_index(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244ModifyTeamIndexRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let team_index = msg.team_index.ok_or(AppError::InvalidRequest)?;
    let reply = ctx
        .player()?
        .activity
        .act244_modify_team_index(ctx.state.db, activity_id, team_index)
        .await?;
    ctx.send_reply(CmdId::Act244ModifyTeamIndexCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_upgrade_hero(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244UpgradeHeroRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let hero_id = msg.hero_id.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act244_upgrade_hero(ctx.state.db, activity_id, hero_id)
        .await?;
    if let Some(item_push) = result.item_push {
        ctx.notify(CmdId::Act244ItemPushCmd, item_push).await?;
    }
    ctx.send_reply(CmdId::Act244UpgradeHeroCmd, result.reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_active_talent(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244ActiveTalentRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let talent_id = msg.talent_id.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act244_active_talent(ctx.state.db, activity_id, talent_id)
        .await?;
    if let Some(item_push) = result.item_push {
        ctx.notify(CmdId::Act244ItemPushCmd, item_push).await?;
    }
    ctx.send_reply(CmdId::Act244ActiveTalentCmd, result.reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_reset_talent(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let msg = Act244ResetTalentRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let talent_branch = msg.talent_branch.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act244_reset_talent(ctx.state.db, activity_id, talent_branch)
        .await?;
    if let Some(item_push) = result.item_push {
        ctx.notify(CmdId::Act244ItemPushCmd, item_push).await?;
    }
    ctx.send_reply(CmdId::Act244ResetTalentCmd, result.reply, 0, req.up_tag)
        .await
}

pub async fn on_act244_receive_star_bonus(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = Act244ReceiveStarBonusRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act244_receive_star_bonus(ctx.state.db, activity_id)
        .await?;
    push::send_applied_reward_pushes(
        ctx,
        player_id,
        result.rewards,
        result.material_changes,
        Some(MaterialGetApproach::Activity),
    )
    .await?;
    ctx.send_reply(
        CmdId::Act244ReceiveStarBonusCmd,
        result.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_act244_receive_challenge_bonus(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = Act244ReceiveChallengeBonusRequest::decode(&req.data[..])?;
    let activity_id = msg.activity_id.ok_or(AppError::InvalidRequest)?;
    let result = ctx
        .player()?
        .activity
        .act244_receive_challenge_bonus(ctx.state.db, activity_id)
        .await?;
    push::send_applied_reward_pushes(
        ctx,
        player_id,
        result.rewards,
        result.material_changes,
        Some(MaterialGetApproach::Activity),
    )
    .await?;
    ctx.send_reply(
        CmdId::Act244ReceiveChallengeBonusCmd,
        result.reply,
        0,
        req.up_tag,
    )
    .await
}
