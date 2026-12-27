use crate::{
    error::{AppError, ClientResultCode},
    net::{context::ConnectionContext, packet::ClientPacket},
};
use prost::Message;
use sonettobuf::{
    BeforeStartWeekwalkBattleRequest, ChangeMapRequest, ChangeWeekwalkHeroGroupSelectRequest,
    CmdId, ExploreInteractReply, ExploreInteractRequest, ExploreItemChangePush, ExploreItemNo,
    ExploreMoveReply, ExploreMoveRequest, ExploreStep, ExploreStepPush, ExploreUseItemReply,
    ExploreUseItemRequest, GetExploreInfoRequest, MarkPopDeepRuleRequest, MarkPopDeepSettleRequest,
    MarkPopShallowSettleRequest, MarkShowBuffRequest, MarkShowFinishedRequest, ResetLayerRequest,
    SelectNotCdHeroRequest, WeekwalkDialogHistoryRequest, WeekwalkDialogRequest,
    WeekwalkGeneralRequest, WeekwalkHeroRecommendRequest, WeekwalkVer2ChangeHeroGroupSelectRequest,
    WeekwalkVer2ChooseSkillRequest, WeekwalkVer2GetSettleInfoRequest,
    WeekwalkVer2HeroRecommendRequest, WeekwalkVer2MarkPopRuleRequest,
    WeekwalkVer2MarkPreSettleReply, WeekwalkVer2MarkPreSettleRequest,
    WeekwalkVer2MarkShowFinishedRequest, WeekwalkVer2ResetLayerRequest,
};

pub async fn on_interact(ctx: &mut ConnectionContext, req: ClientPacket) -> Result<(), AppError> {
    let request = ExploreInteractRequest::decode(&req.data[..])?;
    let outcome = ctx
        .player()?
        .exploration
        .interact(
            ctx.state.db,
            request.id.ok_or(AppError::InvalidRequest)?,
            request.params,
        )
        .await?;
    match outcome.action {
        logic::exploration::InteractAction::Transfer { x, y, direction } => {
            ctx.notify(
                CmdId::ExploreStepPushCmd,
                ExploreStepPush {
                    steps: vec![ExploreStep {
                        param: Some(
                            serde_json::json!({
                                "stepType": 8,
                                "x": x,
                                "y": y,
                                "triggerInteractId": outcome.id,
                                "dir": direction,
                            })
                            .to_string(),
                        ),
                    }],
                },
            )
            .await?;
        }
        logic::exploration::InteractAction::ItemChanged(item) => {
            ctx.notify(
                CmdId::ExploreItemChangePushCmd,
                ExploreItemChangePush {
                    explore_items: vec![ExploreItemNo {
                        uid: Some(item.uid),
                        item_id: Some(item.item_id),
                        quantity: Some(item.quantity),
                        status: Some(item.status),
                    }],
                },
            )
            .await?;
        }
    }
    ctx.send_reply(
        CmdId::ExploreInteractCmd,
        ExploreInteractReply {
            id: Some(outcome.id),
            params: Some(String::new()),
        },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_use_item(ctx: &mut ConnectionContext, req: ClientPacket) -> Result<(), AppError> {
    let request = ExploreUseItemRequest::decode(&req.data[..])?;
    let outcome = ctx
        .player()?
        .exploration
        .use_item(
            ctx.state.db,
            request.uid.ok_or(AppError::InvalidRequest)?,
            request.posx.ok_or(AppError::InvalidRequest)?,
            request.posy.ok_or(AppError::InvalidRequest)?,
            request.interact_id,
        )
        .await?;
    if let Some(item) = outcome.deselected_item {
        ctx.notify(
            CmdId::ExploreItemChangePushCmd,
            ExploreItemChangePush {
                explore_items: vec![ExploreItemNo {
                    uid: Some(item.uid),
                    item_id: Some(item.item_id),
                    quantity: Some(item.quantity),
                    status: Some(item.status),
                }],
            },
        )
        .await?;
    }
    ctx.notify(
        CmdId::ExploreStepPushCmd,
        ExploreStepPush {
            steps: vec![ExploreStep {
                param: Some(
                    serde_json::json!({
                        "stepType": 10,
                        "itemUid": outcome.selected_uid,
                    })
                    .to_string(),
                ),
            }],
        },
    )
    .await?;
    ctx.send_reply(
        CmdId::ExploreUseItemCmd,
        ExploreUseItemReply {
            uid: Some(outcome.uid),
        },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_move(ctx: &mut ConnectionContext, req: ClientPacket) -> Result<(), AppError> {
    let request = ExploreMoveRequest::decode(&req.data[..])?;
    let outcome = ctx
        .player()?
        .exploration
        .move_to(
            ctx.state.db,
            request.posx.ok_or(AppError::InvalidRequest)?,
            request.posy.ok_or(AppError::InvalidRequest)?,
            request.interact_id,
        )
        .await?;
    if !outcome.steps.is_empty() {
        ctx.notify(
            CmdId::ExploreStepPushCmd,
            ExploreStepPush {
                steps: outcome
                    .steps
                    .into_iter()
                    .map(|step| ExploreStep {
                        param: Some(
                            serde_json::json!({
                                "stepType": 1,
                                "x": step.x,
                                "y": step.y,
                                "direction": step.direction,
                            })
                            .to_string(),
                        ),
                    })
                    .collect(),
            },
        )
        .await?;
    }
    ctx.send_reply(CmdId::ExploreMoveCmd, ExploreMoveReply {}, 0, req.up_tag)
        .await
}

pub async fn on_change_map(ctx: &mut ConnectionContext, req: ClientPacket) -> Result<(), AppError> {
    let request = ChangeMapRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .change_map(
            ctx.state.db,
            request.map_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::ChangeMapCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_get_explore_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    GetExploreInfoRequest::decode(&req.data[..])?;
    let reply = ctx.player()?.exploration.info(ctx.state.db).await?;
    ctx.send_reply(CmdId::GetExploreInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_get_explore_simple_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let reply = ctx.player()?.exploration.simple_info(ctx.state.db).await?;
    ctx.send_reply(CmdId::GetExploreSimpleInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_get_weekwalk_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let reply = ctx.player()?.weekwalk.info(ctx.state.db).await?;
    ctx.send_reply(CmdId::GetWeekwalkInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_before_start_weekwalk_battle(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = BeforeStartWeekwalkBattleRequest::decode(&req.data[..])?;
    let db = ctx.state.db;
    let reply = ctx
        .player_mut()?
        .weekwalk
        .select_battle(
            db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.element_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::BeforeStartWeekwalkBattleCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_change_weekwalk_hero_group_select(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = ChangeWeekwalkHeroGroupSelectRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .change_group_selection(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.battle_id.ok_or(AppError::InvalidRequest)?,
            request.select.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(
        CmdId::ChangeWeekwalkHeroGroupSelectCmd,
        reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_weekwalk_dialog(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkDialogRequest::decode(&req.data[..])?;
    let (reply, update) = ctx
        .player()?
        .weekwalk
        .dialog(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.element_id.ok_or(AppError::InvalidRequest)?,
            request.option.unwrap_or_default(),
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkDialogCmd, reply, 0, req.up_tag)
        .await?;
    ctx.notify(CmdId::WeekwalkInfoUpdatePushCmd, update).await
}

pub async fn on_weekwalk_dialog_history(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkDialogHistoryRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .store_dialog_history(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.element_id.ok_or(AppError::InvalidRequest)?,
            request.historylist,
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkDialogHistoryCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_mark_pop_shallow_settle(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    MarkPopShallowSettleRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .mark_pop_shallow_settle(ctx.state.db)
        .await?;
    ctx.send_reply(CmdId::MarkPopShallowSettleCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_mark_show_finished(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = MarkShowFinishedRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .mark_show_finished(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::MarkShowFinishedCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_mark_pop_deep_settle(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    MarkPopDeepSettleRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .mark_pop_deep_settle(ctx.state.db)
        .await?;
    ctx.send_reply(CmdId::MarkPopDeepSettleCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_mark_pop_deep_rule(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    MarkPopDeepRuleRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .mark_pop_deep_rule(ctx.state.db)
        .await?;
    ctx.send_reply(CmdId::MarkPopDeepRuleCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_mark_show_buff(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = MarkShowBuffRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .mark_show_buff(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::MarkShowBuffCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_reset_layer(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = ResetLayerRequest::decode(&req.data[..])?;
    let db = ctx.state.db;
    let reply = ctx
        .player_mut()?
        .weekwalk
        .reset_layer(
            db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.battle_id,
        )
        .await?;
    ctx.send_reply(CmdId::ResetLayerCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_select_not_cd_hero(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = SelectNotCdHeroRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .select_not_cd_hero(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.hero_id,
        )
        .await?;
    ctx.send_reply(CmdId::SelectNotCdHeroCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_general(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkGeneralRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .general(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.element_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkGeneralCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_hero_recommend(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkHeroRecommendRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .weekwalk
        .hero_recommend(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.element_id.unwrap_or_default(),
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkHeroRecommendCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_ver2_get_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let cmd = CmdId::WeekwalkVer2GetInfoCmd;
    match ctx
        .player()?
        .exploration
        .weekwalk_v2_info(ctx.state.db)
        .await
    {
        Ok(reply) => ctx.send_reply(cmd, reply, 0, req.up_tag).await,
        Err(logic::LogicError::WeekwalkV2Inactive) => {
            ctx.send_empty_reply(
                cmd,
                Vec::new(),
                ClientResultCode::InvalidOperation.id(),
                req.up_tag,
            )
            .await
        }
        Err(error) => Err(error.into()),
    }
}

pub async fn on_weekwalk_ver2_mark_pre_settle(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    WeekwalkVer2MarkPreSettleRequest::decode(&req.data[..])?;
    ctx.player()?
        .exploration
        .mark_weekwalk_v2_previous_settlement_shown(ctx.state.db)
        .await?;
    ctx.send_reply(
        CmdId::WeekwalkVer2MarkPreSettleCmd,
        WeekwalkVer2MarkPreSettleReply {},
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_weekwalk_ver2_mark_show_finished(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkVer2MarkShowFinishedRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .mark_weekwalk_v2_finished_shown(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkVer2MarkShowFinishedCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_ver2_change_hero_group_select(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkVer2ChangeHeroGroupSelectRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .change_weekwalk_v2_group(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.battle_id.ok_or(AppError::InvalidRequest)?,
            request.select.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(
        CmdId::WeekwalkVer2ChangeHeroGroupSelectCmd,
        reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_weekwalk_ver2_choose_skill(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkVer2ChooseSkillRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .choose_weekwalk_v2_skill(
            ctx.state.db,
            request.no.ok_or(AppError::InvalidRequest)?,
            request.skill_ids,
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkVer2ChooseSkillCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_ver2_mark_pop_rule(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    WeekwalkVer2MarkPopRuleRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .mark_weekwalk_v2_pop_rule(ctx.state.db)
        .await?;
    ctx.send_reply(CmdId::WeekwalkVer2MarkPopRuleCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_ver2_reset_layer(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkVer2ResetLayerRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .reset_weekwalk_v2_layer(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
            request.battle_id,
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkVer2ResetLayerCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_ver2_get_settle_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    WeekwalkVer2GetSettleInfoRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .weekwalk_v2_settle_info(ctx.state.db)
        .await?;
    ctx.send_reply(CmdId::WeekwalkVer2GetSettleInfoCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_weekwalk_ver2_hero_recommend(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = WeekwalkVer2HeroRecommendRequest::decode(&req.data[..])?;
    let reply = ctx
        .player()?
        .exploration
        .weekwalk_v2_hero_recommend(
            ctx.state.db,
            request.layer_id.ok_or(AppError::InvalidRequest)?,
        )
        .await?;
    ctx.send_reply(CmdId::WeekwalkVer2HeroRecommendCmd, reply, 0, req.up_tag)
        .await
}
