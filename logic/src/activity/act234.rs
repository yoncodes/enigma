use super::*;
use database::db::game::activity234;
use sonettobuf::{
    Act234AcceptRewardReply, Act234ExploreReply, Act234FinishGameReply, Get234InfoReply,
};

pub struct Act234RewardClaim {
    pub reply: Act234AcceptRewardReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub async fn act234_info(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
) -> Result<Get234InfoReply, AppError> {
    act234_info_at(
        db,
        player_id,
        activity_id,
        common::time::ServerTime::now_ms(),
    )
    .await
}

async fn act234_info_at(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    now_ms: i64,
) -> Result<Get234InfoReply, AppError> {
    let activity_id = resolve_activity_id(activity_id)?;
    activity234::sync_at(db, player_id, activity_id, now_ms).await?;
    let state = activity234::get(db, player_id, activity_id).await?;

    Ok(Get234InfoReply {
        activity_id: Some(activity_id),
        finish_game_count: Some(state.finish_game_count.max(0) as u32),
        total_score: Some(state.total_score.max(0) as u32),
        accepted_reward_id: Some(state.accepted_reward_id.max(0) as u32),
        game_record: Some(state.game_record),
    })
}

pub async fn finish_act234_game(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    score: Option<i32>,
    game_record: Option<String>,
) -> Result<Act234FinishGameReply, AppError> {
    finish_act234_game_at(
        db,
        player_id,
        activity_id,
        score,
        game_record,
        common::time::ServerTime::now_ms(),
    )
    .await
}

async fn finish_act234_game_at(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    score: Option<i32>,
    game_record: Option<String>,
    now_ms: i64,
) -> Result<Act234FinishGameReply, AppError> {
    let activity_id = resolve_activity_id(activity_id)?;
    let raw_score = score.unwrap_or_default().max(0);
    activity234::sync_at(db, player_id, activity_id, now_ms).await?;
    let current = activity234::get(db, player_id, activity_id).await?;
    let points = adjusted_score(activity_id, current.finish_game_count, raw_score);
    let state = activity234::finish_game_at(
        db,
        player_id,
        activity_id,
        points,
        max_score(activity_id),
        game_record.as_deref().unwrap_or_default(),
        now_ms,
    )
    .await?;

    Ok(Act234FinishGameReply {
        activity_id: Some(activity_id),
        finish_game_count: Some(state.finish_game_count.max(0) as u32),
        total_score: Some(state.total_score.max(0) as u32),
    })
}

pub async fn accept_act234_reward(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
) -> Result<Act234RewardClaim, AppError> {
    let activity_id = resolve_activity_id(activity_id)?;
    activity234::sync(db, player_id, activity_id).await?;
    let state = activity234::get(db, player_id, activity_id).await?;

    let mut eligible: Vec<_> = config::configs::get()
        .activity234_milestone_bonus
        .iter()
        .filter(|row| {
            row.activity_id == activity_id
                && row.reward_id > state.accepted_reward_id
                && state.total_score >= row.coin_num
        })
        .collect();
    eligible.sort_by_key(|row| row.reward_id);

    if eligible.is_empty() {
        return Err(AppError::InvalidRequest);
    }

    let mut combined = reward::RewardSet::default();
    for row in &eligible {
        combined.extend(reward::parse(&row.bonus));
    }
    let material_changes = combined.material_changes();
    let rewards = reward::apply(db, player_id, combined).await?;
    let highest_reward_id = eligible
        .last()
        .map(|row| row.reward_id)
        .unwrap_or(state.accepted_reward_id);
    activity234::accept_reward(db, player_id, activity_id, highest_reward_id).await?;

    Ok(Act234RewardClaim {
        reply: Act234AcceptRewardReply {
            activity_id: Some(activity_id),
            accepted_reward_id: Some(highest_reward_id.max(0) as u32),
        },
        rewards,
        material_changes,
    })
}

pub async fn explore_act234(activity_id: Option<i32>) -> Result<Act234ExploreReply, AppError> {
    let activity_id = resolve_activity_id(activity_id)?;
    Ok(Act234ExploreReply {
        activity_id: Some(activity_id),
    })
}

fn resolve_activity_id(activity_id: Option<i32>) -> Result<i32, AppError> {
    activity_id
        .filter(|id| *id > 0)
        .or_else(|| {
            config::configs::get()
                .activity234_control
                .iter()
                .map(|row| row.activity_id)
                .max()
        })
        .ok_or(AppError::InvalidRequest)
}

fn adjusted_score(activity_id: i32, finish_game_count: i32, raw_score: i32) -> i32 {
    let Some(control) = config::configs::get()
        .activity234_control
        .iter()
        .find(|row| row.activity_id == activity_id)
    else {
        return raw_score;
    };

    let base = if control.single_score_limit > 0 {
        raw_score.min(control.single_score_limit)
    } else {
        raw_score
    };
    if finish_game_count < control.magnification_count && control.magnification_rate > 1 {
        base.saturating_mul(control.magnification_rate)
    } else {
        base
    }
}

fn max_score(activity_id: i32) -> i32 {
    config::configs::get()
        .activity234_milestone_bonus
        .iter()
        .filter(|row| row.activity_id == activity_id)
        .map(|row| row.coin_num)
        .max()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn act234_finish_game_and_accept_reward_flow() {
        let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data_dir);
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        database::run_migrations(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at) VALUES (234, 'act234', 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let info = act234_info(&pool, 234, Some(13717)).await.unwrap();
        assert_eq!(info.finish_game_count, Some(0));
        assert_eq!(info.total_score, Some(0));
        assert_eq!(info.accepted_reward_id, Some(0));

        // First game gets magnificationRate=3x (200 * 3 = 600, unlocking rewardId 1 & 2).
        let finish1 = finish_act234_game(&pool, 234, Some(13717), Some(200), Some("r1".into()))
            .await
            .unwrap();
        assert_eq!(finish1.finish_game_count, Some(1));
        assert_eq!(finish1.total_score, Some(600));

        let claim = accept_act234_reward(&pool, 234, Some(13717)).await.unwrap();
        assert_eq!(claim.reply.accepted_reward_id, Some(2));
        assert!(!claim.material_changes.is_empty());

        // Second game has no magnification (200 * 1 = 200 -> total 800, unlocking rewardId 3).
        let finish2 = finish_act234_game(&pool, 234, Some(13717), Some(200), None)
            .await
            .unwrap();
        assert_eq!(finish2.finish_game_count, Some(2));
        assert_eq!(finish2.total_score, Some(800));

        let explore = explore_act234(Some(13717)).await.unwrap();
        assert_eq!(explore.activity_id, Some(13717));
    }

    #[tokio::test]
    async fn act234_resets_finish_game_count_daily_while_keeping_total_score() {
        let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data_dir);
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        database::run_migrations(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at) VALUES (235, 'act234_daily', 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let day1_ms = 20_800_i64 * 86_400_000 + 36_000_000;
        let day2_ms = day1_ms + 86_400_000;

        let finish1 = finish_act234_game_at(&pool, 235, Some(14022), Some(200), None, day1_ms)
            .await
            .unwrap();
        assert_eq!(finish1.finish_game_count, Some(1));
        assert_eq!(finish1.total_score, Some(600));

        let finish2 =
            finish_act234_game_at(&pool, 235, Some(14022), Some(550), None, day1_ms + 60_000)
                .await
                .unwrap();
        assert_eq!(finish2.finish_game_count, Some(2));
        assert_eq!(finish2.total_score, Some(1150));

        // Next server day: finish_game_count resets to 0, total_score persists.
        let day2_info = act234_info_at(&pool, 235, Some(14022), day2_ms)
            .await
            .unwrap();
        assert_eq!(day2_info.finish_game_count, Some(0));
        assert_eq!(day2_info.total_score, Some(1150));

        // First play of the new day receives the 3x multiplier again.
        let finish3 =
            finish_act234_game_at(&pool, 235, Some(14022), Some(200), None, day2_ms + 60_000)
                .await
                .unwrap();
        assert_eq!(finish3.finish_game_count, Some(1));
        assert_eq!(finish3.total_score, Some(1750));
    }
}
