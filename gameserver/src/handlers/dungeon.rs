use crate::{
    dungeon,
    error::AppError,
    net::context::ConnectionContext,
    net::packet::ClientPacket,
    player::battle::ActiveBattle,
    tower, tower_compose,
    util::{push, task_events},
};
use config::configs;
use database::db::game::achievements::AchievementSnapshotScope;
use logic::{task::TaskEvent, types::material_get_approach::MaterialGetApproach};
use prost::Message;
use sonettobuf::{
    AutoRoundRequest, BeginRoundRequest, CmdId, CoverDungeonRecordReply, CoverDungeonRecordRequest,
    DungeonInfosPush, EndDungeonReply, EndDungeonRequest, EndFightReply, EndFightRequest,
    EnterQteRoundRequest, EntityInfoReply, EntityInfoRequest, GetFightCardDeckDetailInfoReply,
    GetFightCardDeckDetailInfoRequest, GetFightCardDeckInfoReply, GetFightCardDeckInfoRequest,
    GetFightOperReply, GetFightOperRequest, GetFightRecordGroupReply, GetFightRecordGroupRequest,
    GetMapElementRecordRequest, GetPointRewardRequest, GetPuzzleProgressRequest,
    InstructionDungeonFinalRewardRequest, InstructionDungeonInfoRequest,
    InstructionDungeonOpenRequest, InstructionDungeonRewardRequest, MapElementRequest,
    PuzzleFinishRequest, ReconnectFightRequest, RefreshAssistRequest, ResetRoundRequest,
    RewardPointUpdatePush, SavePuzzleProgressRequest, SonnetWordPush, StartDungeonReply,
    StartDungeonRequest, TeachingUpdateInfoPush, UpdateOpenPush, UseClothSkillRequest,
    UseQteSkillRequest,
};

pub async fn on_refresh_assist(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = RefreshAssistRequest::decode(&req.data[..])?;
    let reply = dungeon::refresh_assist(ctx.state.db, player_id, request).await?;
    ctx.send_reply(CmdId::RefreshAssistCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_entity_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = EntityInfoRequest::decode(&req.data[..])?;
    let entity_info = ctx
        .player()?
        .battle
        .entity_info(request.uid.ok_or(AppError::InvalidRequest)?)?;
    ctx.send_reply(
        CmdId::EntityInfoCmd,
        EntityInfoReply {
            entity_info: Some(entity_info),
        },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_get_fight_card_deck_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = GetFightCardDeckInfoRequest::decode(&req.data[..])?;
    let deck_infos = ctx
        .player()?
        .battle
        .card_deck(request.r#type.unwrap_or_default())?;
    ctx.send_reply(
        CmdId::GetFightCardDeckInfoCmd,
        GetFightCardDeckInfoReply {
            deck_infos,
            device_infos: Vec::new(),
        },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_get_fight_card_deck_detail_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let request = GetFightCardDeckDetailInfoRequest::decode(&req.data[..])?;
    let deck_infos = ctx
        .player()?
        .battle
        .card_deck(request.r#type.unwrap_or_default())?;
    ctx.send_reply(
        CmdId::GetFightCardDeckDetailInfoCmd,
        GetFightCardDeckDetailInfoReply {
            deck_infos,
            device_infos: Vec::new(),
        },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_get_puzzle_progress(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = GetPuzzleProgressRequest::decode(&req.data[..])?;
    let reply = dungeon::get_puzzle_progress(
        ctx.state.db,
        player_id,
        msg.element_id.ok_or(AppError::InvalidRequest)?,
    )
    .await?;
    ctx.send_reply(CmdId::GetPuzzleProgressCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_save_puzzle_progress(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = SavePuzzleProgressRequest::decode(&req.data[..])?;
    let reply = dungeon::save_puzzle_progress(
        ctx.state.db,
        player_id,
        msg.element_id.ok_or(AppError::InvalidRequest)?,
        msg.progress.ok_or(AppError::InvalidRequest)?,
    )
    .await?;
    ctx.send_reply(CmdId::SavePuzzleProgressCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_puzzle_finish(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = PuzzleFinishRequest::decode(&req.data[..])?;
    let reply = dungeon::finish_puzzle(
        ctx.state.db,
        player_id,
        msg.element_id.ok_or(AppError::InvalidRequest)?,
    )
    .await?;
    ctx.send_reply(CmdId::PuzzleFinishCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_map_element(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = MapElementRequest::decode(&req.data[..])?;
    let element_id = request.element_id.ok_or(AppError::InvalidRequest)?;
    let completion = logic::dungeon::DungeonManager::new(player_id)
        .complete_map_element(
            ctx.state.db,
            element_id,
            request.dialog_ids,
            request.record.unwrap_or_default(),
        )
        .await?;

    push::send_applied_reward_pushes(
        ctx,
        player_id,
        completion.rewards,
        completion.material_changes,
        Some(MaterialGetApproach::Explore),
    )
    .await?;
    let sonnet_words = logic::sonnet::SonnetManager::new(player_id)
        .on_map_element_completed(ctx.state.db, element_id)
        .await?;
    if !sonnet_words.is_empty() {
        ctx.notify(
            CmdId::SonnetWordPushCmd,
            SonnetWordPush {
                words: sonnet_words,
            },
        )
        .await?;
    }
    if let Some((chapter_id, value)) = completion.reward_point {
        ctx.notify(
            CmdId::RewardPointUpdatePushCmd,
            RewardPointUpdatePush {
                chapter_id: Some(chapter_id),
                value: Some(value),
            },
        )
        .await?;
    }
    ctx.send_reply(CmdId::MapElementCmd, completion.reply, 0, req.up_tag)
        .await?;
    push::send_dungeon_map_progression(ctx, player_id).await?;
    task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::MapElement)
        .await
}

pub async fn on_get_map_element_record(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = GetMapElementRecordRequest::decode(&req.data[..])?;
    let reply = logic::dungeon::DungeonManager::new(player_id)
        .map_element_records(ctx.state.db, request.element_ids)
        .await?;
    ctx.send_reply(CmdId::GetMapElementRecordCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_reset_round(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    ResetRoundRequest::decode(&req.data[..])?;
    let reply = ctx.player()?.battle.reset_round()?;
    ctx.send_reply(CmdId::ResetRoundCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_use_cloth_skill(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = UseClothSkillRequest::decode(&req.data[..])?;
    let mut active = ctx
        .player()?
        .battle
        .active_snapshot()
        .ok_or(AppError::InvalidRequest)?;
    let (reply, redeal) = active.use_cloth_skill(request)?;
    let pool = ctx.state.db;
    ctx.player_mut()?
        .battle
        .commit_active(pool, player_id, active)
        .await?;
    if let Some(redeal) = redeal {
        ctx.notify(CmdId::RedealCardInfoPushCmd, redeal).await?;
    }
    ctx.send_reply(CmdId::UseClothSkillCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_enter_qte_round(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    EnterQteRoundRequest::decode(&req.data[..])?;
    let mut active = ctx
        .player()?
        .battle
        .active_snapshot()
        .ok_or(AppError::InvalidRequest)?;
    let reply = active.enter_qte_round()?;
    let pool = ctx.state.db;
    ctx.player_mut()?
        .battle
        .commit_active(pool, player_id, active)
        .await?;
    ctx.send_reply(CmdId::EnterQteRoundCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_use_qte_skill(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = UseQteSkillRequest::decode(&req.data[..])?;
    let mut active = ctx
        .player()?
        .battle
        .active_snapshot()
        .ok_or(AppError::InvalidRequest)?;
    let reply = active.use_qte_skill(request)?;
    let pool = ctx.state.db;
    ctx.player_mut()?
        .battle
        .commit_active(pool, player_id, active)
        .await?;
    ctx.send_reply(CmdId::UseQteSkillCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_get_dungeon(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    crate::session::reconcile_periodic_resets(ctx, common::time::ServerTime::now_ms()).await?;
    let (reply, dungeons) = dungeon::dungeon_info(ctx.state.db, player_id).await?;

    ctx.send_reply(CmdId::GetDungeonCmd, reply, 0, req.up_tag)
        .await?;

    for chunk in dungeons.chunks(100) {
        ctx.notify(
            CmdId::DungeonInfosPushCmd,
            DungeonInfosPush {
                dungeon_infos: chunk.iter().cloned().map(Into::into).collect(),
            },
        )
        .await?;
    }
    Ok(())
}

pub async fn on_get_point_reward(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = GetPointRewardRequest::decode(&req.data[..])?;
    let claim = logic::dungeon::DungeonManager::new(player_id)
        .claim_point_rewards(ctx.state.db, request.id)
        .await?;

    push::send_applied_reward_pushes(
        ctx,
        player_id,
        claim.rewards,
        claim.material_changes,
        Some(MaterialGetApproach::DungeonRewardPoint),
    )
    .await?;
    ctx.send_reply(CmdId::GetPointRewardCmd, claim.reply, 0, req.up_tag)
        .await
}

pub async fn on_start_dungeon(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = StartDungeonRequest::decode(&req.data[..])?;
    let is_restart = request.is_restart.unwrap_or(false);
    if let Some(matches) = ctx.player()?.battle.saved_start_matches(&request) {
        if !matches {
            return Err(AppError::InvalidRequest);
        }
        if !is_restart {
            return send_active_battle_start(ctx, req.up_tag).await;
        }
        if let Some(active) = ctx.player()?.battle.active_snapshot() {
            let refund = dungeon::settle_refund(ctx.state.db, player_id, &active, false).await?;
            ctx.player_mut()?.battle.clear_active();
            send_refund(ctx, player_id, refund).await?;
        }
    }

    match dungeon::restore_active_fight(ctx.state.db, player_id).await? {
        dungeon::ActiveFightRestore::Missing => {
            if ctx.player()?.battle.has_active() {
                return Err(AppError::InvalidRequest);
            }
        }
        dungeon::ActiveFightRestore::Active(active) => {
            if !dungeon::matches_saved_dungeon_start(&active, &request) {
                return Err(AppError::InvalidRequest);
            }
            if is_restart {
                let refund =
                    dungeon::settle_refund(ctx.state.db, player_id, &active, false).await?;
                ctx.player_mut()?.battle.clear_active();
                send_refund(ctx, player_id, refund).await?;
            } else {
                ctx.player_mut()?.battle.restore_active(*active);
                return send_active_battle_start(ctx, req.up_tag).await;
            }
        }
        dungeon::ActiveFightRestore::Refunded(refund) => {
            ctx.player_mut()?.battle.clear_active();
            send_refund(ctx, player_id, *refund).await?;
        }
    }

    let episode_id = request.episode_id.unwrap_or(0);
    let multiplier = request.multiplication.unwrap_or(1).max(1);

    let game_data = configs::get();
    let episode_cfg = game_data
        .episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    let chapter_id = request.chapter_id.unwrap_or(episode_cfg.chapter_id);
    if !dungeon::can_start_episode(ctx.state.db, player_id, chapter_id, episode_id).await? {
        return Err(AppError::InvalidRequest);
    }

    let weekwalk_context = if logic::weekwalk::is_weekwalk_episode(episode_cfg) {
        Some(ctx.player()?.weekwalk.selected_battle()?)
    } else {
        None
    };
    let weekwalk_v2_context = if logic::exploration::is_weekwalk_v2_episode(episode_cfg) {
        let params = parse_weekwalk_v2_start_params(request.params.as_deref())?;
        Some(
            ctx.player()?
                .exploration
                .prepare_weekwalk_v2_battle(
                    ctx.state.db,
                    params.layer_id,
                    params.element_id,
                    params.choose_skill_ids,
                )
                .await?,
        )
    } else {
        None
    };
    let battle_id = match (weekwalk_context, weekwalk_v2_context.as_ref()) {
        (Some(context), _) => context.battle_id,
        (None, Some(context)) => context.battle_id,
        (None, None) => dungeon::episode_battle_id(ctx.state.db, player_id, episode_cfg).await?,
    };
    if battle_id == 0 {
        if let Some(started_update) =
            dungeon::start_battleless(ctx.state.db, player_id, chapter_id, episode_id, multiplier)
                .await?
        {
            ctx.notify(CmdId::DungeonUpdatePushCmd, started_update)
                .await?;
        }
        ctx.player_mut()?.battle.start_battleless(
            crate::player::battle::PendingBattlelessDungeon {
                chapter_id,
                episode_id,
                multiplier,
            },
        );

        return ctx
            .send_reply(
                CmdId::StartDungeonCmd,
                StartDungeonReply {
                    fight: None,
                    round: None,
                },
                0,
                req.up_tag,
            )
            .await;
    }

    reconcile_analysis_day(ctx, chapter_id).await?;
    let mut active = if let Some(context) = weekwalk_v2_context {
        let active = ActiveBattle::prepare_weekwalk_v2(
            ctx.state.db,
            player_id,
            episode_id,
            request,
            context,
        )
        .await?;
        let context = active
            .weekwalk_v2_context
            .as_ref()
            .ok_or(AppError::InvalidRequest)?;
        ctx.player()?
            .exploration
            .validate_weekwalk_v2_heroes(
                ctx.state.db,
                context.layer_id,
                context.battle_id,
                &active.attacker_hero_ids(),
            )
            .await?;
        active
    } else {
        let mut active =
            ActiveBattle::prepare(ctx.state.db, player_id, episode_id, battle_id, request).await?;
        if let Some(context) = weekwalk_context {
            ctx.player()?
                .weekwalk
                .validate_battle_heroes(ctx.state.db, context.map_id, &active.attacker_hero_ids())
                .await?;
        }
        active.weekwalk_context = weekwalk_context;
        active
    };
    let is_regular_dungeon =
        active.weekwalk_context.is_none() && active.weekwalk_v2_context.is_none();
    active
        .activate_dungeon(ctx.state.db, player_id, episode_cfg)
        .await?;
    ctx.player_mut()?.battle.start_active(active);
    if weekwalk_context.is_some() {
        ctx.player_mut()?.weekwalk.clear_selection();
    }

    if is_regular_dungeon
        && let Some(started_update) =
            dungeon::ensure_started_dungeon_push(ctx.state.db, player_id, chapter_id, episode_id)
                .await?
    {
        ctx.notify(CmdId::DungeonUpdatePushCmd, started_update)
            .await?;
    }
    send_active_battle_start(ctx, req.up_tag).await
}

pub async fn on_reconnect_fight(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    ReconnectFightRequest::decode(&req.data[..])?;
    if !ctx.player()?.battle.has_active() {
        match dungeon::restore_active_fight(ctx.state.db, player_id).await? {
            dungeon::ActiveFightRestore::Missing => {}
            dungeon::ActiveFightRestore::Active(active) => {
                ctx.player_mut()?.battle.restore_active(*active);
            }
            dungeon::ActiveFightRestore::Refunded(refund) => {
                send_refund(ctx, player_id, *refund).await?;
            }
        }
    }
    let reply = ctx.player()?.battle.reconnect_reply();
    let cards = ctx.player()?.battle.reconnect_card_info_push();
    ctx.send_reply(CmdId::ReconnectFightCmd, reply, 0, req.up_tag)
        .await?;
    if let Some(cards) = cards {
        ctx.notify(CmdId::CardInfoPushCmd, cards).await?;
    }
    Ok(())
}

async fn send_active_battle_start(ctx: &mut ConnectionContext, up_tag: u8) -> Result<(), AppError> {
    let (reply, cards) = ctx.player()?.battle.start_payload()?;
    ctx.send_reply(CmdId::StartDungeonCmd, reply, 0, up_tag)
        .await?;
    ctx.notify(CmdId::CardInfoPushCmd, cards).await
}

pub async fn on_instruction_dungeon_info(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    InstructionDungeonInfoRequest::decode(&req.data[..])?;
    let reply = dungeon::instruction_dungeon_info(ctx.state.db, player_id).await?;

    ctx.send_reply(
        CmdId::DungeonInstructionDungeonInfoCmd,
        reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_instruction_dungeon_open(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = InstructionDungeonOpenRequest::decode(&req.data[..])?;
    let (reply, changed) =
        dungeon::instruction_dungeon_open(ctx.state.db, player_id, msg.open_id).await?;

    if changed {
        push::send_instruction_dungeon_info(ctx, player_id).await?;
    }
    ctx.send_reply(CmdId::InstructionDungeonOpenCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_instruction_dungeon_reward(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = InstructionDungeonRewardRequest::decode(&req.data[..])?;
    let claim = dungeon::instruction_dungeon_reward(
        ctx.state.db,
        player_id,
        msg.topic_id.unwrap_or_default(),
    )
    .await?;

    push::send_applied_reward_pushes(ctx, player_id, claim.rewards, claim.material_changes, None)
        .await?;
    push::send_instruction_dungeon_info(ctx, player_id).await?;
    ctx.send_reply(
        CmdId::InstructionDungeonRewardCmd,
        claim.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_instruction_dungeon_final_reward(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    InstructionDungeonFinalRewardRequest::decode(&req.data[..])?;
    let claim = dungeon::instruction_dungeon_final_reward(ctx.state.db, player_id).await?;

    push::send_applied_reward_pushes(ctx, player_id, claim.rewards, claim.material_changes, None)
        .await?;
    push::send_instruction_dungeon_info(ctx, player_id).await?;
    ctx.send_reply(
        CmdId::InstructionDungeonFinalRewardCmd,
        claim.reply,
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_begin_round(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = BeginRoundRequest::decode(&req.data[..])?;
    let active = ctx
        .player()?
        .battle
        .active_snapshot()
        .ok_or(AppError::InvalidRequest)?;
    let (active, reply, wave_push) = active.advance_round_candidate(request)?;
    let pool = ctx.state.db;
    ctx.player_mut()?
        .battle
        .commit_active(pool, player_id, active)
        .await?;

    if let Some(wave_push) = wave_push {
        ctx.notify(CmdId::FightWavePushCmd, wave_push).await?;
    }

    ctx.send_reply(CmdId::BeginRoundCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_auto_round(ctx: &mut ConnectionContext, req: ClientPacket) -> Result<(), AppError> {
    let msg = AutoRoundRequest::decode(&req.data[..])?;
    let planner = ctx.player()?.battle.auto_round_planner()?;
    let reply = tokio::task::spawn_blocking(move || planner.plan(&msg))
        .await
        .map_err(|error| AppError::Custom(format!("auto-round planner failed: {error}")))?
        .map_err(|error| match error {
            ::battle::AutoRoundError::InvalidRequest => AppError::InvalidRequest,
            ::battle::AutoRoundError::Engine(message) => AppError::Custom(message),
        })?;

    ctx.send_reply(CmdId::AutoRoundCmd, reply, 0, req.up_tag)
        .await
}

pub async fn on_fight_end_fight(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = EndFightRequest::decode(&req.data[..])?;
    let active = ctx.player()?.battle.active_snapshot();
    let end = active.as_ref().map(|active| {
        if msg.is_abort.unwrap_or(false) {
            dungeon::abort_end_fight(active)
        } else {
            dungeon::completed_end_fight(active)
        }
    });

    let mut compose_push = None;
    let mut tower_push = None;
    let mut dungeon_settlement = None;
    let mut refund_settlement = None;
    let mut act128_score_updates = None;
    let mut act128_activity_id = None;
    let mut act229_finish = None;
    let mut weekwalk_update = None;
    let mut weekwalk_v2_update = None;
    let mut weekwalk_v2_fail_settle = None;
    let mut tower_victory = false;
    if let Some(active) = active.as_ref() {
        let is_abort = msg.is_abort.unwrap_or(false);
        let compose_handled = tower_compose::matches_battle(active);
        let won = active.is_victory();
        tower_victory = !is_abort && won && active.tower_type.is_some();
        let act229_star = if !is_abort && won && active.act229_context.is_some() {
            Some(active.star()?)
        } else {
            None
        };

        if !is_abort && won && active.weekwalk_context.is_some() {
            weekwalk_update = settle_weekwalk_victory(ctx, active).await?;
        } else if !is_abort && won && active.weekwalk_v2_context.is_some() {
            weekwalk_v2_update = settle_weekwalk_v2_victory(ctx, active).await?;
        } else if !is_abort && won && active.tower_type.is_some() && !compose_handled {
            let tower_victory_settlement =
                tower::settle_victory(ctx.state.db, player_id, active).await?;
            let mut settlement = settle_dungeon_victory(ctx, player_id, active).await?;
            if let Some(victory) = tower_victory_settlement {
                tower_push = Some(victory.push);
                settlement.rewards.extend(victory.rewards);
                let has_tower_first_bonus = !victory.first_bonus.is_empty();
                settlement
                    .end_dungeon
                    .normal_bonus
                    .extend(victory.first_bonus);
                if has_tower_first_bonus {
                    settlement.end_dungeon.first_pass = Some(true);
                }
            }
            compose_push = settlement.compose_push.take();
            dungeon_settlement = Some((settlement, active.chapter_id, active.episode_id));
        } else if !is_abort && won && (compose_handled || active.tower_type.is_none()) {
            let mut settlement = settle_dungeon_victory(ctx, player_id, active).await?;
            compose_push = settlement.compose_push.take();
            dungeon_settlement = Some((settlement, active.chapter_id, active.episode_id));
        } else if is_abort || !won {
            if active.tower_type.is_some() && !compose_handled {
                tower_push = tower::abort_finish_push(ctx.state.db, player_id, active).await?;
            }
            if !is_abort && let Some(context) = active.weekwalk_v2_context.as_ref() {
                weekwalk_v2_fail_settle = Some(sonettobuf::WeekwalkVer2FightSettlePush {
                    layer_id: Some(context.layer_id),
                    battle_id: Some(context.battle_id),
                    result: Some(0),
                    cup_infos: Vec::new(),
                });
            }
            act128_activity_id = configs::get()
                .activity128_battle(active.episode_id, active.battle_id)
                .map(|route| route.activity_id);
            act128_score_updates =
                dungeon::act128_score_dungeon_updates(ctx.state.db, player_id, active).await?;
            let mut settlement = if is_abort {
                dungeon::settle_refund(ctx.state.db, player_id, active, false).await?
            } else {
                dungeon::settle_failed(ctx.state.db, player_id, active, true).await?
            };
            compose_push = settlement.compose_push.take();
            refund_settlement = Some(settlement);
        } else if let Some(fight_id) = active.fight_id {
            dungeon::finish_fight_instance(ctx.state.db, player_id, fight_id).await?;
        }

        if let (Some(context), Some(star)) = (active.act229_context, act229_star) {
            let db = ctx.state.db;
            let finish = ctx
                .player()?
                .activity
                .finish_act229_battle(
                    db,
                    context.activity_id,
                    context.stage_id,
                    active.current_round(),
                    star,
                    &active.act229_heroes(),
                )
                .await?;
            let tasks = ctx
                .player_mut()?
                .tasks
                .sync_act229(db, context.activity_id)
                .await?;
            let role_badges = ctx
                .player()?
                .profile
                .sync_act229_dungeon_badges(db, context.activity_id)
                .await?;
            act229_finish = Some((finish, tasks, role_badges));
        }
        ctx.player_mut()?.battle.clear_active();
    }
    if let Some(settle) = compose_push {
        ctx.notify(CmdId::TowerComposeFightSettlePushCmd, settle)
            .await?;
    }
    if let Some(tower_push) = tower_push {
        ctx.notify(CmdId::TowerBattleFinishPushCmd, tower_push)
            .await?;
    }
    if let Some((settlement, chapter_id, episode_id)) = dungeon_settlement {
        send_completed_dungeon(ctx, player_id, chapter_id, episode_id, settlement).await?;
    }
    if let Some(settlement) = refund_settlement {
        send_refund(ctx, player_id, settlement).await?;
    }
    if let Some((dungeon_update, end_dungeon)) = act128_score_updates {
        if let Some(activity_id) = act128_activity_id {
            send_act128_rank_red_dots(ctx, activity_id).await?;
        }
        ctx.notify(CmdId::DungeonUpdatePushCmd, dungeon_update)
            .await?;
        ctx.notify(CmdId::DungeonEndDungeonPushCmd, end_dungeon)
            .await?;
        task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::Act128)
            .await?;
    }
    if let Some((finish, tasks, role_badges)) = act229_finish {
        task_events::notify_tasks(ctx, tasks).await?;
        if let Some(role_badges) = role_badges {
            ctx.notify(CmdId::RoleBadgeUpdatePushCmd, role_badges)
                .await?;
        }
        ctx.notify(CmdId::Act229BattleFinishPushCmd, finish).await?;
        task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::Act229)
            .await?;
    }
    if let Some((update, tasks, end_dungeon)) = weekwalk_update {
        ctx.notify(CmdId::WeekwalkInfoUpdatePushCmd, update).await?;
        task_events::notify_tasks(ctx, tasks).await?;
        ctx.notify(CmdId::DungeonEndDungeonPushCmd, end_dungeon)
            .await?;
        task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::Weekwalk)
            .await?;
    }
    if let Some((settlement, end_dungeon)) = weekwalk_v2_update {
        send_weekwalk_v2_victory(ctx, settlement, Some(end_dungeon)).await?;
        task_events::sync_snapshot_achievements(
            ctx,
            player_id,
            AchievementSnapshotScope::WeekwalkV2,
        )
        .await?;
    }
    if tower_victory {
        task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::Tower)
            .await?;
    }
    if let Some(fail_settle) = weekwalk_v2_fail_settle {
        ctx.notify(CmdId::WeekwalkVer2FightSettlePushCmd, fail_settle)
            .await?;
    }
    if let Some(end) = end {
        push::send_end_fight_push(ctx, end).await?;
    }
    ctx.send_reply(CmdId::FightEndFightCmd, EndFightReply {}, 0, req.up_tag)
        .await
}

pub async fn on_get_fight_record_group(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = GetFightRecordGroupRequest::decode(&req.data[..])?;
    let fight_group = dungeon::load_dungeon_record(
        ctx.state.db,
        player_id,
        request.episode_id.unwrap_or_default(),
    )
    .await?;

    ctx.send_reply(
        CmdId::GetFightRecordGroupCmd,
        GetFightRecordGroupReply { fight_group },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_get_fight_oper(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    GetFightOperRequest::decode(&req.data[..])?;
    let episode_id = ctx.player()?.battle.replay_episode_id()?;
    let oper_records =
        dungeon::load_dungeon_record_operations(ctx.state.db, player_id, episode_id).await?;

    ctx.send_reply(
        CmdId::GetFightOperCmd,
        GetFightOperReply { oper_records },
        0,
        req.up_tag,
    )
    .await
}

pub async fn on_dungeon_end_dungeon(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let msg = EndDungeonRequest::decode(&req.data[..])?;
    let active = ctx.player()?.battle.active_snapshot();

    if let Some(active) = active.as_ref() {
        if msg.is_abort.unwrap_or(false)
            && (active.weekwalk_context.is_some() || active.weekwalk_v2_context.is_some())
        {
            let refund = dungeon::settle_refund(ctx.state.db, player_id, active, false).await?;
            ctx.player_mut()?.battle.clear_active();
            send_refund(ctx, player_id, refund).await?;
            push::send_end_fight_push(ctx, dungeon::abort_end_fight(active)).await?;
        } else if msg.is_abort.unwrap_or(false) {
            let tower_push = tower::abort_finish_push(ctx.state.db, player_id, active).await?;
            let (dungeon_update, end_dungeon) =
                match dungeon::act128_score_dungeon_updates(ctx.state.db, player_id, active).await?
                {
                    Some(updates) => updates,
                    None => dungeon::abort_dungeon_updates(ctx.state.db, player_id, active).await?,
                };
            let act128_activity_id = configs::get()
                .activity128_battle(active.episode_id, active.battle_id)
                .map(|route| route.activity_id);
            let refund = dungeon::settle_refund(ctx.state.db, player_id, active, false).await?;
            ctx.player_mut()?.battle.clear_active();
            send_refund(ctx, player_id, refund).await?;
            if let Some(tower_push) = tower_push {
                ctx.notify(CmdId::TowerBattleFinishPushCmd, tower_push)
                    .await?;
            }
            if let Some(activity_id) = act128_activity_id {
                send_act128_rank_red_dots(ctx, activity_id).await?;
            }
            push::send_instruction_dungeon_info(ctx, player_id).await?;
            ctx.notify(CmdId::DungeonUpdatePushCmd, dungeon_update)
                .await?;
            ctx.notify(CmdId::DungeonEndDungeonPushCmd, end_dungeon)
                .await?;
            if act128_activity_id.is_some() {
                task_events::sync_snapshot_achievements(
                    ctx,
                    player_id,
                    AchievementSnapshotScope::Act128,
                )
                .await?;
            }
            push::send_end_fight_push(ctx, dungeon::abort_end_fight(active)).await?;
        } else if active.is_victory() {
            if let Some((update, tasks, _)) = settle_weekwalk_victory(ctx, active).await? {
                ctx.player_mut()?.battle.clear_active();
                ctx.notify(CmdId::WeekwalkInfoUpdatePushCmd, update).await?;
                task_events::notify_tasks(ctx, tasks).await?;
            } else if let Some((settlement, _)) = settle_weekwalk_v2_victory(ctx, active).await? {
                ctx.player_mut()?.battle.clear_active();
                send_weekwalk_v2_victory(ctx, settlement, None).await?;
            } else {
                let mut settlement = settle_dungeon_victory(ctx, player_id, active).await?;
                if let Some(compose) = settlement.compose_push.take() {
                    ctx.notify(CmdId::TowerComposeFightSettlePushCmd, compose)
                        .await?;
                }
                send_completed_dungeon(
                    ctx,
                    player_id,
                    active.chapter_id,
                    active.episode_id,
                    settlement,
                )
                .await?;
            }
        } else {
            let act128_activity_id = configs::get()
                .activity128_battle(active.episode_id, active.battle_id)
                .map(|route| route.activity_id);
            let score_updates =
                dungeon::act128_score_dungeon_updates(ctx.state.db, player_id, active).await?;
            let mut refund = dungeon::settle_failed(ctx.state.db, player_id, active, true).await?;
            ctx.player_mut()?.battle.clear_active();
            if let Some(compose) = refund.compose_push.take() {
                ctx.notify(CmdId::TowerComposeFightSettlePushCmd, compose)
                    .await?;
            }
            send_refund(ctx, player_id, refund).await?;
            if let Some((dungeon_update, end_dungeon)) = score_updates {
                if let Some(activity_id) = act128_activity_id {
                    send_act128_rank_red_dots(ctx, activity_id).await?;
                }
                ctx.notify(CmdId::DungeonUpdatePushCmd, dungeon_update)
                    .await?;
                ctx.notify(CmdId::DungeonEndDungeonPushCmd, end_dungeon)
                    .await?;
                task_events::sync_snapshot_achievements(
                    ctx,
                    player_id,
                    AchievementSnapshotScope::Act128,
                )
                .await?;
            }
            push::send_end_fight_push(ctx, dungeon::completed_end_fight(active)).await?;
        }
    } else if let Some(battleless) = ctx.player_mut()?.battle.take_battleless() {
        if msg.is_abort.unwrap_or(false) {
            let (dungeon_update, end_dungeon) = dungeon::battleless_abort_updates(
                ctx.state.db,
                player_id,
                battleless.chapter_id,
                battleless.episode_id,
            )
            .await?;
            ctx.notify(CmdId::DungeonUpdatePushCmd, dungeon_update)
                .await?;
            ctx.notify(CmdId::DungeonEndDungeonPushCmd, end_dungeon)
                .await?;
        } else {
            let settlement = dungeon::settle_battleless(
                ctx.state.db,
                player_id,
                battleless.chapter_id,
                battleless.episode_id,
                dungeon::DungeonCompletion {
                    star: 1,
                    total_round: 0,
                    multiplier: battleless.multiplier,
                    fight_group: None,
                },
                &Default::default(),
            )
            .await?;
            push::send_cost_pushes(
                ctx,
                player_id,
                settlement.cost.item_ids,
                settlement.cost.currency_ids,
            )
            .await?;
            send_completed_dungeon(
                ctx,
                player_id,
                battleless.chapter_id,
                battleless.episode_id,
                settlement.dungeon,
            )
            .await?;
        }
    }

    ctx.send_reply(
        CmdId::DungeonEndDungeonCmd,
        EndDungeonReply {},
        0,
        req.up_tag,
    )
    .await
}

async fn reconcile_analysis_day(
    ctx: &mut ConnectionContext,
    chapter_id: i32,
) -> Result<(), AppError> {
    if dungeon::entry::analysis_chapter_type(chapter_id).is_some() {
        crate::session::reconcile_periodic_resets(ctx, common::time::ServerTime::now_ms()).await?;
    }
    Ok(())
}

async fn settle_dungeon_victory(
    ctx: &mut ConnectionContext,
    player_id: i64,
    active: &ActiveBattle,
) -> Result<dungeon::DungeonSettlement, AppError> {
    let star = active.star()?;
    let round = active.current_round();
    reconcile_analysis_day(ctx, active.chapter_id).await?;
    let record =
        dungeon::prepare_dungeon_record(ctx.state.db, player_id, active, star, round).await?;
    let settlement = dungeon::settle_active(
        ctx.state.db,
        player_id,
        active,
        dungeon::DungeonCompletion {
            star,
            total_round: round,
            multiplier: active.multiplication.unwrap_or(1).max(1),
            fight_group: active.fight_group.as_ref(),
        },
        &record,
    )
    .await?;
    ctx.player_mut()?.battle.complete_active(record.pending);
    Ok(settlement)
}

async fn settle_weekwalk_victory(
    ctx: &mut ConnectionContext,
    active: &ActiveBattle,
) -> Result<
    Option<(
        sonettobuf::WeekwalkInfoUpdatePush,
        Vec<logic::task::UserTask>,
        sonettobuf::EndDungeonPush,
    )>,
    AppError,
> {
    let Some(context) = active.weekwalk_context else {
        return Ok(None);
    };
    let fight_id = active.fight_id.ok_or(AppError::InvalidRequest)?;
    let star = active.star()?;
    let used_heroes = active.attacker_hero_ids();
    let (update, tasks) = ctx
        .player()?
        .weekwalk
        .complete_battle(ctx.state.db, context, star, fight_id, &used_heroes)
        .await?;
    ctx.player_mut()?.tasks.record_updates(&tasks);
    let end_dungeon = sonettobuf::EndDungeonPush {
        chapter_id: Some(active.chapter_id),
        episode_id: Some(active.episode_id),
        player_exp: Some(0),
        star: Some(star),
        update_dungeon_record: Some(false),
        can_update_dungeon_record: Some(false),
        old_record_round: Some(0),
        new_record_round: Some(0),
        first_pass: Some(false),
        extra_str: Some(String::new()),
        assist_user_id: Some(0),
        total_round: Some(active.current_round()),
        ..Default::default()
    };
    Ok(Some((update, tasks, end_dungeon)))
}

#[derive(serde::Deserialize)]
struct WeekwalkV2StartParams {
    #[serde(rename = "layerId")]
    layer_id: i32,
    #[serde(rename = "elementId")]
    element_id: i32,
    #[serde(rename = "chooseSkillIds", default)]
    choose_skill_ids: Vec<i32>,
}

fn parse_weekwalk_v2_start_params(raw: Option<&str>) -> Result<WeekwalkV2StartParams, AppError> {
    let raw = raw.ok_or(AppError::InvalidRequest)?;
    serde_json::from_str(raw).map_err(|_| AppError::InvalidRequest)
}

async fn settle_weekwalk_v2_victory(
    ctx: &mut ConnectionContext,
    active: &ActiveBattle,
) -> Result<
    Option<(
        logic::exploration::WeekwalkV2BattleSettlement,
        sonettobuf::EndDungeonPush,
    )>,
    AppError,
> {
    let Some(context) = active.weekwalk_v2_context.as_ref() else {
        return Ok(None);
    };
    let fight_id = active.fight_id.ok_or(AppError::InvalidRequest)?;
    let used_heroes = active.attacker_hero_ids();
    let finished_tasks = active.finished_fight_task_ids();
    let hero_stats = active.weekwalk_v2_hero_stats();
    let settlement = ctx
        .player()?
        .exploration
        .complete_weekwalk_v2_battle(
            ctx.state.db,
            context,
            fight_id,
            &used_heroes,
            &finished_tasks,
            &hero_stats,
        )
        .await?;
    ctx.player_mut()?
        .tasks
        .record_updates(&settlement.task_updates);
    let end_dungeon = sonettobuf::EndDungeonPush {
        chapter_id: Some(active.chapter_id),
        episode_id: Some(active.episode_id),
        player_exp: Some(0),
        star: Some(0),
        update_dungeon_record: Some(false),
        can_update_dungeon_record: Some(false),
        old_record_round: Some(0),
        new_record_round: Some(0),
        first_pass: Some(false),
        extra_str: Some(String::new()),
        assist_user_id: Some(0),
        total_round: Some(active.current_round()),
        ..Default::default()
    };
    Ok(Some((settlement, end_dungeon)))
}

async fn send_weekwalk_v2_victory(
    ctx: &mut ConnectionContext,
    settlement: logic::exploration::WeekwalkV2BattleSettlement,
    end_dungeon: Option<sonettobuf::EndDungeonPush>,
) -> Result<(), AppError> {
    ctx.notify(
        CmdId::WeekwalkVer2FightSettlePushCmd,
        settlement.fight_settle,
    )
    .await?;
    task_events::notify_tasks(ctx, settlement.task_updates).await?;
    ctx.notify(CmdId::WeekwalkVer2InfoUpdatePushCmd, settlement.info_update)
        .await?;
    if let Some(settle_info_update) = settlement.settle_info_update {
        ctx.notify(
            CmdId::WeekwalkVer2SettleInfoUpdatePushCmd,
            settle_info_update,
        )
        .await?;
    }
    if let Some(end_dungeon) = end_dungeon {
        ctx.notify(CmdId::DungeonEndDungeonPushCmd, end_dungeon)
            .await?;
    }
    Ok(())
}

pub async fn on_cover_dungeon_record(
    ctx: &mut ConnectionContext,
    req: ClientPacket,
) -> Result<(), AppError> {
    let player_id = ctx.player()?.id;
    let request = CoverDungeonRecordRequest::decode(&req.data[..])?;
    let pending = ctx.player_mut()?.battle.take_pending_record();
    let is_cover = dungeon::cover_dungeon_record(
        ctx.state.db,
        player_id,
        pending,
        request.is_cover.unwrap_or(false),
    )
    .await?;

    ctx.send_reply(
        CmdId::CoverDungeonRecordCmd,
        CoverDungeonRecordReply {
            is_cover: Some(is_cover),
        },
        0,
        req.up_tag,
    )
    .await
}

async fn send_dungeon_settlement(
    ctx: &mut ConnectionContext,
    player_id: i64,
    settlement: dungeon::DungeonSettlement,
) -> Result<(), AppError> {
    task_events::notify_tasks(ctx, settlement.tasks).await?;
    push::send_hero_update_push(ctx, player_id, settlement.hero_ids).await?;
    if !settlement.open_infos.is_empty() {
        ctx.notify(
            CmdId::UpdateOpenPushCmd,
            UpdateOpenPush {
                open_infos: settlement.open_infos,
            },
        )
        .await?;
    }
    push::send_dungeon_completion_reward_pushes(ctx, player_id, settlement.rewards).await?;
    if let Some(value) = settlement.reward_point {
        ctx.notify(
            CmdId::RewardPointUpdatePushCmd,
            RewardPointUpdatePush {
                chapter_id: Some(0),
                value: Some(value),
            },
        )
        .await?;
    }
    push::send_dungeon_map_progression(ctx, player_id).await?;
    push::send_instruction_dungeon_progression(ctx, player_id).await?;
    ctx.notify(CmdId::DungeonUpdatePushCmd, settlement.dungeon_update)
        .await?;
    if let Some(act153_push) = settlement.act153_push {
        ctx.notify(CmdId::Act153CountChangePushCmd, act153_push)
            .await?;
    }
    ctx.notify(CmdId::DungeonEndDungeonPushCmd, settlement.end_dungeon)
        .await
}

pub(crate) async fn send_completed_dungeon(
    ctx: &mut ConnectionContext,
    player_id: i64,
    chapter_id: i32,
    episode_id: i32,
    mut settlement: dungeon::DungeonSettlement,
) -> Result<(), AppError> {
    let cost = std::mem::take(&mut settlement.cost);
    push::send_cost_pushes(ctx, player_id, cost.item_ids, cost.currency_ids).await?;
    if logic::teaching::is_teaching_episode(episode_id) {
        let info = logic::teaching::snapshot(ctx.state.db, player_id).await?;
        ctx.notify(
            CmdId::TeachingUpdateInfoPushCmd,
            TeachingUpdateInfoPush {
                teaching_info: Some(info),
            },
        )
        .await?;
    }
    let multiplier = settlement.multiplier.max(1);
    notify_dungeon_pass_tasks(
        ctx,
        player_id,
        chapter_id,
        settlement.kill_count,
        multiplier,
    )
    .await?;
    let act128_activity_id = configs::get()
        .episode
        .get(episode_id)
        .and_then(|episode| configs::get().activity128_battle(episode_id, episode.battle_id))
        .map(|route| route.activity_id);
    if let Some(activity_id) = act128_activity_id {
        send_act128_rank_red_dots(ctx, activity_id).await?;
    }
    send_dungeon_settlement(ctx, player_id, settlement).await?;
    task_events::notify(ctx, player_id, TaskEvent::EpisodeFinish { episode_id }).await?;
    if act128_activity_id.is_some() {
        task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::Act128)
            .await?;
    }
    task_events::sync_snapshot_achievements(ctx, player_id, AchievementSnapshotScope::Dungeon).await
}

async fn send_act128_rank_red_dots(
    ctx: &mut ConnectionContext,
    activity_id: i32,
) -> Result<(), AppError> {
    let groups = ctx
        .player()?
        .red_dot
        .act128_rank_groups(ctx.state.db, activity_id)
        .await?;
    push::send_red_dot_groups(ctx, groups).await
}

async fn notify_dungeon_pass_tasks(
    ctx: &mut ConnectionContext,
    player_id: i64,
    chapter_id: i32,
    kill_count: i32,
    multiplier: i32,
) -> Result<(), AppError> {
    for chapter_type in dungeon::dungeon_pass_types(chapter_id) {
        task_events::notify(
            ctx,
            player_id,
            TaskEvent::DungeonPass {
                chapter_type,
                count: multiplier,
            },
        )
        .await?;
    }
    task_events::notify(
        ctx,
        player_id,
        TaskEvent::DoneCount {
            name: "DungeonPass",
            count: multiplier,
        },
    )
    .await?;
    let total_kills = kill_count.saturating_mul(multiplier);
    if total_kills > 0 {
        task_events::notify(
            ctx,
            player_id,
            TaskEvent::DoneCount {
                name: "KillEnemy",
                count: total_kills,
            },
        )
        .await?;
    }
    Ok(())
}

async fn send_refund(
    ctx: &mut ConnectionContext,
    player_id: i64,
    settlement: dungeon::RefundSettlement,
) -> Result<(), AppError> {
    task_events::notify_tasks(ctx, settlement.tasks).await?;
    push::send_applied_reward_pushes(ctx, player_id, settlement.rewards, Vec::new(), None).await
}

#[cfg(test)]
mod tests;
