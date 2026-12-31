use crate::{error::AppError, player::battle::ActiveBattle};
use database::{db::game::tower as tower_db, models::game::tower::TowerType};
use sonettobuf::{
    GetTowerInfoReply, TowerBattleFinishPush, TowerMopUpReply, TowerResetSubEpisodeReply,
};
use sqlx::SqlitePool;

pub async fn info(db: &SqlitePool, player_id: i64) -> Result<GetTowerInfoReply, AppError> {
    let (info, opens, towers, assist_bosses) = tower_db::get_tower_info(db, player_id).await?;
    Ok(GetTowerInfoReply {
        tower_opens: opens.into_iter().map(Into::into).collect(),
        towers,
        assist_bosses: assist_bosses.into_iter().map(Into::into).collect(),
        mop_up_times: Some(info.mop_up_times),
        trial_hero_season: Some(info.trial_hero_season),
    })
}

pub async fn mop_up(
    db: &SqlitePool,
    player_id: i64,
    times: i32,
) -> Result<
    (
        TowerMopUpReply,
        crate::logic::reward::AppliedRewards,
        Vec<(u32, u32, i32)>,
    ),
    AppError,
> {
    if times <= 0 {
        return Err(AppError::InvalidRequest);
    }
    let pass_layer = tower_db::tower_pass_layer(db, player_id, TowerType::Normal.id(), 0)
        .await?
        .ok_or(AppError::InvalidRequest)?;
    let reward =
        mop_up_reward(config::configs::get(), pass_layer).ok_or(AppError::InvalidRequest)?;
    let mut tx = db.begin().await?;
    let remaining = tower_db::consume_mop_up_times_in_transaction(&mut tx, player_id, times)
        .await?
        .ok_or(AppError::InvalidRequest)?;
    let mut rewards = crate::logic::reward::parse(reward);
    rewards.scale(times);
    let material_changes = rewards.material_changes();
    let applied = crate::logic::reward::RewardManager::new(player_id)
        .apply_in_transaction(&mut tx, db, rewards)
        .await?;
    tx.commit().await?;

    Ok((
        TowerMopUpReply {
            times: Some(times),
            mop_up_times: Some(remaining),
        },
        applied,
        material_changes,
    ))
}

pub(super) fn mop_up_reward(tables: &config::GameDB, pass_layer: i32) -> Option<&str> {
    tables
        .tower_mop_up
        .iter()
        .filter(|row| row.layer_num <= pass_layer)
        .max_by_key(|row| row.layer_num)
        .map(|row| row.reward.as_str())
}

pub async fn reset_sub_episode(
    db: &SqlitePool,
    player_id: i64,
    tower_type: i32,
    tower_id: i32,
    layer_id: i32,
    episode_id: i32,
) -> Result<TowerResetSubEpisodeReply, AppError> {
    let (layer_info, history_high_score) =
        tower_db::reset_sub_episode(db, player_id, tower_type, tower_id, layer_id, episode_id)
            .await?
            .ok_or(AppError::InvalidRequest)?;
    Ok(TowerResetSubEpisodeReply {
        tower_type: Some(tower_type),
        tower_id: Some(tower_id),
        layer_id: None,
        sub_episode: Some(episode_id),
        layer_info: Some(layer_info),
        history_high_score: Some(history_high_score),
        params: None,
    })
}

pub struct TowerVictorySettlement {
    pub push: TowerBattleFinishPush,
    pub rewards: crate::logic::reward::AppliedRewards,
    pub first_bonus: Vec<sonettobuf::MaterialData>,
}

pub async fn settle_victory(
    db: &SqlitePool,
    player_id: i64,
    active: &ActiveBattle,
) -> Result<Option<TowerVictorySettlement>, AppError> {
    let Some(tower_type) = active.tower_type else {
        return Ok(None);
    };
    let tower_id = active.tower_id.unwrap_or_default();
    let layer_id = active.layer_id.unwrap_or_default();
    let difficulty = active.difficulty.unwrap_or_default();
    let assist_boss_id = active
        .fight_group
        .as_ref()
        .and_then(|group| group.assist_boss_id)
        .unwrap_or_default();
    let tables = config::configs::get();
    let required_episodes = layer_episode_ids(tables, tower_type, tower_id, layer_id, difficulty);
    let record = tower_db::record_battle_victory(
        db,
        player_id,
        tower_type,
        tower_id,
        layer_id,
        difficulty,
        active.episode_id,
        assist_boss_id,
        &required_episodes,
    )
    .await?;

    let (rewards, first_bonus) = if record.first_clear
        && let Some(reward_str) = first_clear_reward(
            tables,
            tower_type,
            tower_id,
            layer_id,
            difficulty,
            active.episode_id,
        )
        && !reward_str.is_empty()
    {
        let reward_set = crate::logic::reward::parse(reward_str);
        let first_bonus = reward_set
            .material_changes()
            .into_iter()
            .map(
                |(material_type, material_id, quantity)| sonettobuf::MaterialData {
                    materil_type: Some(material_type),
                    materil_id: Some(material_id),
                    quantity: Some(quantity),
                },
            )
            .collect();
        let applied = crate::logic::reward::RewardManager::new(player_id)
            .apply(db, reward_set)
            .await?;
        (applied, first_bonus)
    } else {
        (crate::logic::reward::AppliedRewards::default(), Vec::new())
    };

    Ok(Some(TowerVictorySettlement {
        push: TowerBattleFinishPush {
            r#type: Some(tower_type),
            tower_id: Some(tower_id),
            layer_id: Some(layer_id),
            difficulty: Some(difficulty),
            score: Some(0),
            boss_level: Some(
                record
                    .boss_level
                    .or(active.assist_boss_level)
                    .unwrap_or_default(),
            ),
            team_level: Some(active.team_level.unwrap_or_default()),
            layer: record.layer,
            history_high_score: Some(record.history_high_score),
            params: None,
        },
        rewards,
        first_bonus,
    }))
}

fn first_clear_reward(
    tables: &config::GameDB,
    tower_type: i32,
    tower_id: i32,
    layer_id: i32,
    difficulty: i32,
    episode_id: i32,
) -> Option<&str> {
    match tower_type {
        value if value == TowerType::Normal.id() => tables
            .tower_permanent_episode
            .iter()
            .find(|row| row.layer_id == layer_id)
            .map(|row| row.first_reward.as_str()),
        value if value == TowerType::Boss.id() && layer_id == 0 => tables
            .tower_boss_teach
            .iter()
            .find(|row| {
                row.tower_id == tower_id
                    && (row.teach_id == difficulty || row.episode_id == episode_id)
            })
            .map(|row| row.first_bonus.as_str()),
        value if value == TowerType::Boss.id() => tables
            .tower_boss_episode
            .iter()
            .find(|row| row.tower_id == tower_id && row.layer_id == layer_id)
            .map(|row| row.first_reward.as_str()),
        _ => None,
    }
}

fn layer_episode_ids(
    tables: &config::GameDB,
    tower_type: i32,
    tower_id: i32,
    layer_id: i32,
    difficulty: i32,
) -> Vec<i32> {
    match tower_type {
        value if value == TowerType::Normal.id() => tables
            .tower_permanent_episode
            .iter()
            .find(|row| row.layer_id == layer_id)
            .map(|row| {
                row.episode_ids
                    .split('|')
                    .filter_map(|id| id.parse::<i32>().ok())
                    .collect()
            })
            .unwrap_or_default(),
        value if value == TowerType::Boss.id() => tables
            .tower_boss_episode
            .iter()
            .filter(|row| row.tower_id == tower_id && row.layer_id == layer_id)
            .map(|row| row.episode_id)
            .collect(),
        value if value == TowerType::Limited.id() => tables
            .tower_limited_episode
            .iter()
            .filter(|row| {
                row.season == tower_id && row.layer_id == layer_id && row.difficulty == difficulty
            })
            .map(|row| row.episode_id)
            .collect(),
        _ => Vec::new(),
    }
}

pub async fn abort_finish_push(
    db: &SqlitePool,
    player_id: i64,
    active: &ActiveBattle,
) -> Result<Option<TowerBattleFinishPush>, AppError> {
    let Some(tower_type) = active.tower_type else {
        return Ok(None);
    };
    let tower_id = active.tower_id.unwrap_or_default();
    let layer_id = active.layer_id.unwrap_or_default();
    let layer = tower_db::layer_info(db, player_id, tower_type, tower_id, layer_id).await?;
    let history_high_score =
        tower_db::tower_history_high_score(db, player_id, tower_type, tower_id)
            .await?
            .unwrap_or_default();

    Ok(Some(TowerBattleFinishPush {
        r#type: Some(tower_type),
        tower_id: Some(tower_id),
        layer_id: Some(layer_id),
        difficulty: Some(active.difficulty.unwrap_or_default()),
        score: Some(0),
        boss_level: Some(active.assist_boss_level.unwrap_or_default()),
        team_level: Some(active.team_level.unwrap_or_default()),
        layer,
        history_high_score: Some(history_high_score),
        params: None,
    }))
}
