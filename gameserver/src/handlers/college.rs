use crate::{
    error::AppError,
    net::{context::ConnectionContext, packet::ClientPacket},
    types::material_get_approach::MaterialGetApproach,
    util::push,
};
use logic::college::CollegeManager;
use prost::Message;
use sonettobuf::{
    CmdId, CollegeBuildingConfirmEntryRequest, CollegeBuildingLockEntryRequest,
    CollegeBuildingRecruitmentConfirmRequest, CollegeBuildingRecruitmentRequest,
    CollegeBuildingRefinedRequest, CollegeBuildingSlotOperRequest, CollegeBuildingUpgradeRequest,
    CollegeCharacterDismissRequest, CollegeCharacterUpgradeRequest, CollegeClientDataUpdateRequest,
    CollegeEndRoundRequest, CollegeEventOptionRequest, CollegeHotfix1Request,
    CollegeHotfix2Request, CollegeHotfix3Request, CollegeMilestoneActiveNodeRequest,
    CollegeMilestoneClaimRequest, CollegeMilestoneReadStateRequest, CollegeSceneInfoRequest,
    CollegeWorldMapSlotOperRequest,
};

pub async fn on_college_scene_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let _ = CollegeSceneInfoRequest::decode(&req.data[..])?;
    let reply = CollegeManager::new(player_id)
        .scene_info(ctx.state.db)
        .await?;
    ctx.send_reply(CmdId::CollegeSceneInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_college_end_round(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let _ = CollegeEndRoundRequest::decode(&req.data[..])?;
    let res = CollegeManager::new(player_id)
        .end_round(ctx.state.db)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeEndRoundCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_client_data_update(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeClientDataUpdateRequest::decode(&req.data[..])?;
    let res = CollegeManager::new(player_id)
        .update_client_data(ctx.state.db, msg.client_data.unwrap_or_default())
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeClientDataUpdateCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_world_map_slot_oper(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeWorldMapSlotOperRequest::decode(&req.data[..])?;
    let area_id = msg.area_id.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .world_map_slot_oper(ctx.state.db, area_id, msg.uid)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeWorldMapSlotOperCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_building_slot_oper(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeBuildingSlotOperRequest::decode(&req.data[..])?;
    let building_id = msg.id.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .building_slot_oper(ctx.state.db, building_id, msg.uid)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeBuildingSlotOperCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_building_upgrade(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeBuildingUpgradeRequest::decode(&req.data[..])?;
    let building_id = msg.id.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .building_upgrade(ctx.state.db, building_id)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeBuildingUpgradeCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_building_refined(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeBuildingRefinedRequest::decode(&req.data[..])?;
    let uid = msg.uid.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .building_refined(ctx.state.db, uid)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeBuildingRefinedCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_building_lock_entry(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeBuildingLockEntryRequest::decode(&req.data[..])?;
    let uid = msg.uid.ok_or(AppError::InvalidRequest)?;
    let entry_index = msg.entry_index.ok_or(AppError::InvalidRequest)?;
    let lock = msg.lock.unwrap_or(false);
    let res = CollegeManager::new(player_id)
        .building_lock_entry(ctx.state.db, uid, entry_index, lock)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeBuildingLockEntryCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_building_confirm_entry(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeBuildingConfirmEntryRequest::decode(&req.data[..])?;
    let confirm_type = msg.r#type.unwrap_or(0);
    let res = CollegeManager::new(player_id)
        .building_confirm_entry(ctx.state.db, confirm_type)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(
        CmdId::CollegeBuildingConfirmEntryCmd,
        res.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_college_building_recruitment(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let _ = CollegeBuildingRecruitmentRequest::decode(&req.data[..])?;
    let res = CollegeManager::new(player_id)
        .building_recruitment(ctx.state.db)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(
        CmdId::CollegeBuildingRecruitmentCmd,
        res.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_college_building_recruitment_confirm(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeBuildingRecruitmentConfirmRequest::decode(&req.data[..])?;
    let confirm_type = msg.r#type.unwrap_or(0);
    let res = CollegeManager::new(player_id)
        .building_recruitment_confirm(ctx.state.db, confirm_type, msg.index)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(
        CmdId::CollegeBuildingRecruitmentConfirmCmd,
        res.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_college_character_upgrade(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeCharacterUpgradeRequest::decode(&req.data[..])?;
    let uid = msg.uid.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .character_upgrade(ctx.state.db, uid)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeCharacterUpgradeCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_character_dismiss(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeCharacterDismissRequest::decode(&req.data[..])?;
    let uid = msg.uid.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .character_dismiss(ctx.state.db, uid)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeCharacterDismissCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_event_option(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeEventOptionRequest::decode(&req.data[..])?;
    let event_id = msg.event_id.ok_or(AppError::InvalidRequest)?;
    let option_index = msg.option_index.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .event_option(ctx.state.db, event_id, option_index)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeEventOptionCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_milestone_active_node(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeMilestoneActiveNodeRequest::decode(&req.data[..])?;
    let id = msg.id.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .milestone_active_node(ctx.state.db, id)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(
        CmdId::CollegeMilestoneActiveNodeCmd,
        res.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_college_milestone_claim(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let _ = CollegeMilestoneClaimRequest::decode(&req.data[..])?;
    let res = CollegeManager::new(player_id)
        .milestone_claim(ctx.state.db)
        .await?;
    push::send_applied_reward_pushes(
        ctx,
        player_id,
        res.rewards,
        res.material_changes,
        Some(MaterialGetApproach::Activity),
    )
    .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(CmdId::CollegeMilestoneClaimCmd, res.reply, 0, req.up_tag)
        .await
}

pub async fn on_college_milestone_read_state(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeMilestoneReadStateRequest::decode(&req.data[..])?;
    let id = msg.id.ok_or(AppError::InvalidRequest)?;
    let res = CollegeManager::new(player_id)
        .milestone_read_state(ctx.state.db, id)
        .await?;
    ctx.notify(CmdId::CollegesPushCmd, res.push).await?;
    ctx.send_reply(
        CmdId::CollegeMilestoneReadStateCmd,
        res.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_college_hotfix_1(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeHotfix1Request::decode(&req.data[..])?;
    let reply = CollegeManager::new(player_id).hotfix1(msg.int_params, msg.str_params);
    ctx.send_reply(CmdId::CollegeHotfix1Cmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_college_hotfix_2(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeHotfix2Request::decode(&req.data[..])?;
    let reply = CollegeManager::new(player_id).hotfix2(msg.int_params, msg.str_params);
    ctx.send_reply(CmdId::CollegeHotfix2Cmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_college_hotfix_3(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = CollegeHotfix3Request::decode(&req.data[..])?;
    let reply = CollegeManager::new(player_id).hotfix3(msg.int_params, msg.str_params);
    ctx.send_reply(CmdId::CollegeHotfix3Cmd, reply, 0, req.up_tag)
        .await
}
