use anyhow::Result;
use sqlx::SqlitePool;

pub struct Activity234State {
    pub finish_game_count: i32,
    pub total_score: i32,
    pub accepted_reward_id: i32,
    pub game_record: String,
}

pub async fn sync(pool: &SqlitePool, user_id: i64, activity_id: i32) -> Result<()> {
    sync_at(
        pool,
        user_id,
        activity_id,
        common::time::ServerTime::now_ms(),
    )
    .await
}

pub async fn sync_at(pool: &SqlitePool, user_id: i64, activity_id: i32, now_ms: i64) -> Result<()> {
    sqlx::query(
        "INSERT INTO user_activity234_state (user_id, activity_id, updated_at)
         VALUES (?, ?, ?)
         ON CONFLICT DO NOTHING",
    )
    .bind(user_id)
    .bind(activity_id)
    .bind(now_ms)
    .execute(pool)
    .await?;

    let (finish_game_count, updated_at) = sqlx::query_as::<_, (i32, i64)>(
        "SELECT finish_game_count, updated_at
         FROM user_activity234_state
         WHERE user_id = ? AND activity_id = ?",
    )
    .bind(user_id)
    .bind(activity_id)
    .fetch_one(pool)
    .await?;

    if finish_game_count > 0
        && common::time::ServerTime::server_day(updated_at)
            < common::time::ServerTime::server_day(now_ms)
    {
        sqlx::query(
            "UPDATE user_activity234_state
             SET finish_game_count = 0, updated_at = ?
             WHERE user_id = ? AND activity_id = ?",
        )
        .bind(now_ms)
        .bind(user_id)
        .bind(activity_id)
        .execute(pool)
        .await?;
    }

    Ok(())
}

pub async fn finish_game(
    pool: &SqlitePool,
    user_id: i64,
    activity_id: i32,
    points: i32,
    max_score: i32,
    game_record: &str,
) -> Result<Activity234State> {
    finish_game_at(
        pool,
        user_id,
        activity_id,
        points,
        max_score,
        game_record,
        common::time::ServerTime::now_ms(),
    )
    .await
}

pub async fn finish_game_at(
    pool: &SqlitePool,
    user_id: i64,
    activity_id: i32,
    points: i32,
    max_score: i32,
    game_record: &str,
    now_ms: i64,
) -> Result<Activity234State> {
    let clamped_points = points.max(0);
    let capped_initial = if max_score > 0 {
        clamped_points.min(max_score)
    } else {
        clamped_points
    };

    sqlx::query(
        "INSERT INTO user_activity234_state (
             user_id, activity_id, finish_game_count, total_score, game_record, updated_at
         )
         VALUES (?, ?, 1, ?, ?, ?)
         ON CONFLICT(user_id, activity_id) DO UPDATE SET
             finish_game_count = finish_game_count + 1,
             total_score = CASE
                 WHEN ? > 0 THEN min(total_score + ?, ?)
                 ELSE total_score + ?
             END,
             game_record = excluded.game_record,
             updated_at = excluded.updated_at",
    )
    .bind(user_id)
    .bind(activity_id)
    .bind(capped_initial)
    .bind(game_record)
    .bind(now_ms)
    .bind(max_score)
    .bind(clamped_points)
    .bind(max_score)
    .bind(clamped_points)
    .execute(pool)
    .await?;

    get(pool, user_id, activity_id).await
}

pub async fn accept_reward(
    pool: &SqlitePool,
    user_id: i64,
    activity_id: i32,
    accepted_reward_id: i32,
) -> Result<Activity234State> {
    sqlx::query(
        "UPDATE user_activity234_state
         SET accepted_reward_id = ?, updated_at = ?
         WHERE user_id = ? AND activity_id = ?",
    )
    .bind(accepted_reward_id)
    .bind(common::time::ServerTime::now_ms())
    .bind(user_id)
    .bind(activity_id)
    .execute(pool)
    .await?;

    get(pool, user_id, activity_id).await
}

pub async fn get(pool: &SqlitePool, user_id: i64, activity_id: i32) -> Result<Activity234State> {
    let (finish_game_count, total_score, accepted_reward_id, game_record) =
        sqlx::query_as::<_, (i32, i32, i32, String)>(
            "SELECT finish_game_count, total_score, accepted_reward_id, game_record
             FROM user_activity234_state
             WHERE user_id = ? AND activity_id = ?",
        )
        .bind(user_id)
        .bind(activity_id)
        .fetch_one(pool)
        .await?;

    Ok(Activity234State {
        finish_game_count,
        total_score,
        accepted_reward_id,
        game_record,
    })
}
