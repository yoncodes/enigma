use super::*;

#[derive(Debug, Clone, Default)]
pub struct DungeonRecordStatus {
    pub can_update: bool,
    pub old_round: i32,
    pub new_round: i32,
    pub pending: Option<PendingDungeonRecord>,
    pub(super) auto_save: Option<PendingDungeonRecord>,
}

pub struct DungeonCompletion<'a> {
    pub star: i32,
    pub total_round: i32,
    pub multiplier: i32,
    pub fight_group: Option<&'a sonettobuf::FightGroup>,
}

const SHARED_REWARD_POINT_CHAPTER_ID: i32 = 0;

pub struct DungeonSettlement {
    pub kill_count: i32,
    pub multiplier: i32,
    pub cost: ConsumedRewards,
    pub reward_point: Option<i32>,
    pub hero_ids: Vec<i32>,
    pub rewards: AppliedRewards,
    pub dungeon_update: DungeonUpdatePush,
    pub open_infos: Vec<sonettobuf::OpenInfo>,
    pub end_dungeon: EndDungeonPush,
    pub act153_push: Option<sonettobuf::Act153CountChangePush>,
    pub compose_push: Option<sonettobuf::TowerComposeFightSettlePush>,
    pub tasks: Vec<logic::task::UserTask>,
}

pub struct BattlelessSettlement {
    pub cost: ConsumedRewards,
    pub dungeon: DungeonSettlement,
}

pub struct RefundSettlement {
    pub rewards: AppliedRewards,
    pub compose_push: Option<sonettobuf::TowerComposeFightSettlePush>,
    pub tasks: Vec<logic::task::UserTask>,
}

pub async fn ensure_started_dungeon_push(
    db: &SqlitePool,
    player_id: i64,
    chapter_id: i32,
    episode_id: i32,
) -> Result<Option<DungeonUpdatePush>, AppError> {
    let Some((dungeon_info, chapter_type_nums)) =
        dungeons::ensure_started_dungeon(db, player_id, chapter_id, episode_id).await?
    else {
        return Ok(None);
    };
    Ok(Some(DungeonUpdatePush {
        dungeon_info: Some(dungeon_info.into()),
        chapter_type_nums: chapter_type_nums.into_iter().map(Into::into).collect(),
    }))
}

pub async fn start_battleless(
    db: &SqlitePool,
    player_id: i64,
    chapter_id: i32,
    episode_id: i32,
    multiplier: i32,
) -> Result<Option<DungeonUpdatePush>, AppError> {
    let episode = configs::get()
        .episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    if episode.battle_id != 0 {
        return Err(AppError::InvalidRequest);
    }
    let mut tx = db.begin().await?;
    if dungeons::episode_star_in_transaction(&mut tx, player_id, episode_id).await? == 0 {
        let cost = episode_cost(episode, multiplier.max(1))?;
        reward::RewardManager::new(player_id)
            .check_affordable(&mut tx, &cost)
            .await?;
    }
    let started =
        dungeons::ensure_started_dungeon_in_transaction(&mut tx, player_id, chapter_id, episode_id)
            .await?;
    tx.commit().await?;
    Ok(
        started.map(|(dungeon_info, chapter_type_nums)| DungeonUpdatePush {
            dungeon_info: Some(dungeon_info.into()),
            chapter_type_nums: chapter_type_nums.into_iter().map(Into::into).collect(),
        }),
    )
}

pub async fn battleless_abort_updates(
    db: &SqlitePool,
    player_id: i64,
    chapter_id: i32,
    episode_id: i32,
) -> Result<(DungeonUpdatePush, EndDungeonPush), AppError> {
    let dungeon = dungeons::get_user_dungeon_state(db, player_id, chapter_id, episode_id).await?;
    let chapter_type_nums = dungeons::get_chapter_type_nums(db, player_id).await?;

    Ok((
        DungeonUpdatePush {
            dungeon_info: Some(dungeon.into()),
            chapter_type_nums: chapter_type_nums.into_iter().map(Into::into).collect(),
        },
        EndDungeonPush {
            chapter_id: Some(chapter_id),
            episode_id: Some(episode_id),
            star: Some(0),
            total_round: Some(0),
            extra_str: Some(String::new()),
            assist_user_id: Some(0),
            update_dungeon_record: Some(false),
            can_update_dungeon_record: Some(false),
            first_pass: Some(false),
            ..Default::default()
        },
    ))
}

pub async fn finish_fight_instance(
    db: &SqlitePool,
    player_id: i64,
    fight_id: i64,
) -> Result<(), AppError> {
    battle_db::finish_fight_instance(db, player_id, fight_id).await?;
    Ok(())
}

pub async fn settle_active(
    db: &SqlitePool,
    player_id: i64,
    active: &ActiveBattle,
    completion: DungeonCompletion<'_>,
    record: &DungeonRecordStatus,
) -> Result<DungeonSettlement, AppError> {
    let fight_id = active.fight_id.ok_or(AppError::InvalidRequest)?;
    let consume_entry_cost = active.tower_context.is_none()
        && active.act229_context.is_none()
        && battle_db::load_active_fight(db, player_id)
            .await?
            .filter(|record| record.id == fight_id)
            .is_some_and(|record| record.entry_cost == "{}");
    let mut tx = db.begin().await?;
    let mut settlement = settle_completion_in_transaction(
        &mut tx,
        player_id,
        active.chapter_id,
        active.episode_id,
        completion,
        record,
        consume_entry_cost,
    )
    .await?;
    settlement.kill_count =
        i32::try_from(active.runtime.defeated_defender_count()).unwrap_or(i32::MAX);
    settlement.tasks = logic::activity::settle_act128_score_in_transaction(
        &mut tx,
        player_id,
        active.episode_id,
        active.battle_id,
        active.runtime.activity_score(),
    )
    .await?;
    if let Some(extra) = act128_score_extra(active) {
        settlement.end_dungeon.extra_str = Some(extra);
    }
    settlement.compose_push =
        tower_compose::settle_in_transaction(&mut tx, player_id, active).await?;
    battle_db::finish_fight_instance_in_transaction(&mut tx, player_id, fight_id).await?;
    tx.commit().await?;
    Ok(settlement)
}

pub async fn settle_battleless(
    db: &SqlitePool,
    player_id: i64,
    chapter_id: i32,
    episode_id: i32,
    completion: DungeonCompletion<'_>,
    record: &DungeonRecordStatus,
) -> Result<BattlelessSettlement, AppError> {
    let episode = configs::get()
        .episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    if episode.battle_id != 0 {
        return Err(AppError::InvalidRequest);
    }
    let mut tx = db.begin().await?;
    let previous_star =
        dungeons::episode_star_in_transaction(&mut tx, player_id, episode_id).await?;
    let cost = if previous_star == 0 {
        reward::RewardManager::new(player_id)
            .consume(
                &mut tx,
                &episode_cost(episode, completion.multiplier.max(1))?,
            )
            .await?
    } else {
        ConsumedRewards::default()
    };
    let dungeon = settle_completion_in_transaction(
        &mut tx, player_id, chapter_id, episode_id, completion, record, false,
    )
    .await?;
    tx.commit().await?;
    Ok(BattlelessSettlement { cost, dungeon })
}

async fn settle_completion_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    chapter_id: i32,
    episode_id: i32,
    completion: DungeonCompletion<'_>,
    record: &DungeonRecordStatus,
    consume_entry_cost: bool,
) -> Result<DungeonSettlement, AppError> {
    let DungeonCompletion {
        star,
        total_round,
        multiplier,
        fight_group,
    } = completion;
    let multiplier = multiplier.max(1);
    let episode = configs::get()
        .episode
        .get(episode_id)
        .ok_or(AppError::InvalidRequest)?;
    let cost = episode_cost_value(episode);

    let previous_star = dungeons::episode_star_in_transaction(tx, player_id, episode_id).await?;
    let first_pass = previous_star == 0;
    let (free_runs, paid_runs) =
        if let Some(chapter_type) = entry::analysis_chapter_type(chapter_id) {
            let allowance = dungeons::chapter_type_daily_allowance(chapter_type)?;
            let passes =
                dungeons::chapter_type_passes_in_transaction(tx, player_id, chapter_type).await?;
            let free = allowance.saturating_sub(passes).clamp(0, multiplier);
            (free, multiplier - free)
        } else {
            (0, multiplier)
        };
    let consumed_cost = if consume_entry_cost && paid_runs > 0 {
        let entry_cost = episode_cost(episode, paid_runs)?;
        reward::RewardManager::new(player_id)
            .consume(tx, &entry_cost)
            .await?
    } else {
        ConsumedRewards::default()
    };
    let (mut dungeon_info, chapter_type_nums) = dungeons::update_dungeon_progress_in_transaction(
        tx, player_id, chapter_id, episode_id, star, multiplier,
    )
    .await?;
    let reward_point_delta =
        dungeons::episode_star_reward_point_delta(chapter_id, previous_star, star);
    let reward_point = if reward_point_delta > 0 {
        Some(
            dungeons::add_reward_points_in_transaction(
                tx,
                player_id,
                SHARED_REWARD_POINT_CHAPTER_ID,
                reward_point_delta,
            )
            .await?,
        )
    } else {
        None
    };
    let record_updated = if let Some(record) = &record.auto_save {
        let updated = save_dungeon_record_if_faster_in_transaction(tx, player_id, record).await?;
        dungeon_info.has_record = true;
        updated
    } else {
        false
    };
    let hero_ids = if let Some(fight_group) = fight_group {
        HeroManager::new(player_id)
            .gain_battle_faith_in_transaction(tx, fight_group, cost.saturating_mul(multiplier))
            .await?
    } else {
        Vec::new()
    };
    let mut completion_rewards = logic::dungeon::completion_rewards_with_free_runs(
        episode,
        first_pass,
        previous_star,
        star,
        free_runs,
        paid_runs,
    );
    let act153_bonus = logic::activity::consume_act153_in_transaction(
        tx,
        player_id,
        episode_id,
        paid_runs,
        ServerTime::now_ms(),
    )
    .await?;
    let mut drop_bonus = Vec::new();
    let act153_push = if let Some(bonus) = act153_bonus {
        let (extra_rewards, extra_changes) =
            logic::dungeon::double_drop_rewards(episode, bonus.double_runs, &bonus.extra_bonus);
        completion_rewards.rewards.extend(extra_rewards);
        if !extra_changes.is_empty() {
            drop_bonus.push(sonettobuf::DungeonBonusInfo {
                r#type: Some(logic::activity::ACT153_DROP_TYPE),
                bonus: material_data(extra_changes),
            });
        }
        Some(bonus.push)
    } else {
        None
    };
    let rewards = reward::RewardManager::new(player_id)
        .apply_dungeon_in_transaction(tx, completion_rewards.rewards)
        .await?;
    let open_infos = open_infos::reconcile_progression_in_transaction(tx, player_id).await?;

    Ok(DungeonSettlement {
        kill_count: 0,
        multiplier,
        cost: consumed_cost,
        reward_point,
        hero_ids,
        rewards,
        dungeon_update: DungeonUpdatePush {
            dungeon_info: Some(dungeon_info.into()),
            chapter_type_nums: chapter_type_nums.into_iter().map(Into::into).collect(),
        },
        open_infos,
        end_dungeon: EndDungeonPush {
            chapter_id: Some(chapter_id),
            episode_id: Some(episode_id),
            player_exp: Some(completion_rewards.player_exp),
            first_bonus: material_data(completion_rewards.first_bonus),
            normal_bonus: material_data(completion_rewards.normal_bonus),
            star: Some(star),
            advenced_bonus: material_data(completion_rewards.advanced_bonus),
            update_dungeon_record: Some(record_updated),
            can_update_dungeon_record: Some(record.can_update),
            old_record_round: Some(record.old_round),
            new_record_round: Some(record.new_round),
            first_pass: Some(first_pass),
            addition_bonus: Vec::new(),
            time_first_bonus: Vec::new(),
            extra_str: Some(String::new()),
            drop_bonus,
            assist_user_id: Some(0),
            assist_nickname: Some(String::new()),
            total_round: Some(total_round),
        },
        act153_push,
        compose_push: None,
        tasks: Vec::new(),
    })
}

pub async fn settle_refund(
    db: &SqlitePool,
    player_id: i64,
    active: &ActiveBattle,
    include_compose: bool,
) -> Result<RefundSettlement, AppError> {
    let fight_id = active.fight_id.ok_or(AppError::InvalidRequest)?;
    let refund = super::entry::active_refund(db, player_id, active, fight_id).await?;
    settle_refund_rewards(
        db,
        player_id,
        fight_id,
        refund,
        include_compose.then_some(active),
        Some((
            active.episode_id,
            active.battle_id,
            active.runtime.activity_score(),
        )),
    )
    .await
}

pub async fn settle_failed(
    db: &SqlitePool,
    player_id: i64,
    active: &ActiveBattle,
    include_compose: bool,
) -> Result<RefundSettlement, AppError> {
    let fight_id = active.fight_id.ok_or(AppError::InvalidRequest)?;
    let refund = super::entry::active_refund(db, player_id, active, fight_id).await?;
    settle_refund_rewards(
        db,
        player_id,
        fight_id,
        refund,
        include_compose.then_some(active),
        Some((
            active.episode_id,
            active.battle_id,
            active.runtime.activity_score(),
        )),
    )
    .await
}

pub async fn settle_checkpoint_refund(
    db: &SqlitePool,
    player_id: i64,
    fight_id: i64,
    refund: reward::RewardSet,
) -> Result<RefundSettlement, AppError> {
    settle_refund_rewards(db, player_id, fight_id, refund, None, None).await
}

async fn settle_refund_rewards(
    db: &SqlitePool,
    player_id: i64,
    fight_id: i64,
    refund: reward::RewardSet,
    compose_active: Option<&ActiveBattle>,
    activity128_score: Option<(i32, i32, i32)>,
) -> Result<RefundSettlement, AppError> {
    let mut tx = db.begin().await?;
    let rewards = reward::RewardManager::new(player_id)
        .apply_dungeon_in_transaction(&mut tx, refund)
        .await?;
    let compose_push = match compose_active {
        Some(active) => tower_compose::settle_in_transaction(&mut tx, player_id, active).await?,
        None => None,
    };
    let tasks = if let Some((episode_id, battle_id, score)) = activity128_score {
        logic::activity::settle_act128_score_in_transaction(
            &mut tx, player_id, episode_id, battle_id, score,
        )
        .await?
    } else {
        Vec::new()
    };
    battle_db::finish_fight_instance_in_transaction(&mut tx, player_id, fight_id).await?;
    tx.commit().await?;
    Ok(RefundSettlement {
        rewards,
        compose_push,
        tasks,
    })
}

fn material_data(changes: Vec<(u32, u32, i32)>) -> Vec<MaterialData> {
    changes
        .into_iter()
        .map(|(materil_type, materil_id, quantity)| MaterialData {
            materil_type: Some(materil_type),
            materil_id: Some(materil_id),
            quantity: Some(quantity),
        })
        .collect()
}
