use crate::models::game::achievements::Achievement;
use anyhow::Result;
use common::time::ServerTime;
use sqlx::{QueryBuilder, Sqlite, SqlitePool, Transaction};
use std::collections::HashSet;

use super::tasks::TaskEvent;

mod snapshot;

pub use snapshot::AchievementSnapshotScope;

pub const HIDDEN_ACHIEVEMENT_CATEGORY: i32 = 9999;

pub fn is_hidden_achievement_task(task_id: i32) -> bool {
    let tables = config::configs::get();
    tables
        .achievement_task
        .get(task_id)
        .and_then(|task| tables.achievement.get(task.achievement_id))
        .is_some_and(|achievement| achievement.category == HIDDEN_ACHIEVEMENT_CATEGORY)
}

pub async fn get_achievements(pool: &SqlitePool, user_id: i64) -> Result<Vec<Achievement>> {
    let achievements = sqlx::query_as::<_, Achievement>(
        "SELECT * FROM user_achievements WHERE user_id = ? ORDER BY achievement_id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(achievements)
}

pub async fn finished_task_ids(pool: &SqlitePool, user_id: i64) -> Result<HashSet<i32>> {
    let ids: Vec<i32> = sqlx::query_scalar(
        "SELECT achievement_id FROM user_achievements WHERE user_id = ? AND has_finish = 1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(ids.into_iter().collect())
}

pub async fn count_finished_achievements(pool: &SqlitePool, user_id: i64) -> Result<i32> {
    let finished_ids = finished_task_ids(pool, user_id).await?;
    let tables = config::configs::get();
    let distinct: HashSet<i32> = finished_ids
        .into_iter()
        .filter_map(|task_id| {
            let task = tables.achievement_task.get(task_id)?;
            let achievement = tables.achievement.get(task.achievement_id)?;
            (achievement.category != HIDDEN_ACHIEVEMENT_CATEGORY).then_some(achievement.id)
        })
        .collect();
    Ok(i32::try_from(distinct.len()).unwrap_or(i32::MAX))
}

pub async fn reconcile_snapshot(pool: &SqlitePool, user_id: i64) -> Result<Vec<Achievement>> {
    let mut tx = pool.begin().await?;
    let updated =
        snapshot::reconcile_in_transaction(&mut tx, user_id, AchievementSnapshotScope::All, true)
            .await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn reconcile_live_snapshot(
    pool: &SqlitePool,
    user_id: i64,
    scope: AchievementSnapshotScope,
) -> Result<Vec<Achievement>> {
    let mut tx = pool.begin().await?;
    let updated = snapshot::reconcile_in_transaction(&mut tx, user_id, scope, false).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn complete_all(pool: &SqlitePool, user_id: i64) -> Result<Vec<Achievement>> {
    let mut tx = pool.begin().await?;
    for task in config::configs::get().achievement_task.iter() {
        set_snapshot_progress_returning(
            &mut tx,
            user_id,
            task.id,
            task.max_progress,
            task.max_progress,
        )
        .await?;
    }
    tx.commit().await?;
    get_achievements(pool, user_id).await
}

pub async fn sync_event(
    pool: &SqlitePool,
    user_id: i64,
    event: TaskEvent,
) -> Result<Vec<Achievement>> {
    let mut tx = pool.begin().await?;
    let updated = sync_event_in_transaction(&mut tx, user_id, event).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn sync_event_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    event: TaskEvent,
) -> Result<Vec<Achievement>> {
    let now = ServerTime::now_sec_i32();
    let mut updated = Vec::new();
    let mut any_finished = false;

    for task in config::configs::get().achievement_task.iter() {
        let Some(increment) =
            event.achievement_increment(&task.listener_type, &task.listener_param)
        else {
            continue;
        };

        if let Some(achievement) = sqlx::query_as::<_, Achievement>(
            r#"
            INSERT INTO user_achievements (
                user_id, achievement_id, progress, has_finish, is_new,
                finish_time, created_at, updated_at
            ) VALUES (
                ?, ?, MIN(?, ?), ? >= ?, ? >= ?,
                CASE WHEN ? >= ? THEN ? ELSE 0 END, ?, ?
            )
            ON CONFLICT(user_id, achievement_id) DO UPDATE SET
                progress = MIN(?, user_achievements.progress + ?),
                has_finish = user_achievements.progress + ? >= ?,
                is_new = CASE
                    WHEN user_achievements.progress + ? >= ? THEN 1
                    ELSE user_achievements.is_new
                END,
                finish_time = CASE
                    WHEN user_achievements.progress + ? >= ? THEN ?
                    ELSE user_achievements.finish_time
                END,
                updated_at = ?
            WHERE user_achievements.has_finish = 0
            RETURNING *
            "#,
        )
        .bind(user_id)
        .bind(task.id)
        .bind(increment)
        .bind(task.max_progress)
        .bind(increment)
        .bind(task.max_progress)
        .bind(increment)
        .bind(task.max_progress)
        .bind(increment)
        .bind(task.max_progress)
        .bind(now)
        .bind(now)
        .bind(now)
        .bind(task.max_progress)
        .bind(increment)
        .bind(increment)
        .bind(task.max_progress)
        .bind(increment)
        .bind(task.max_progress)
        .bind(increment)
        .bind(task.max_progress)
        .bind(now)
        .bind(now)
        .fetch_optional(&mut **tx)
        .await?
        {
            if achievement.has_finish {
                any_finished = true;
            }
            updated.push(achievement);
        }
    }

    if any_finished {
        let cascaded = snapshot::reconcile_meta_achievements_in_transaction(tx, user_id).await?;
        updated.extend(cascaded);
    }

    Ok(updated)
}

pub(super) async fn upsert_zero_row_if_missing(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    achievement_id: i32,
) -> Result<()> {
    let now = i64::from(ServerTime::now_sec_i32());
    sqlx::query(
        r#"
        INSERT OR IGNORE INTO user_achievements (
            user_id, achievement_id, progress, has_finish, is_new, finish_time, created_at, updated_at
        ) VALUES (?, ?, 0, 0, 0, 0, ?, ?)
        "#,
    )
    .bind(user_id)
    .bind(achievement_id)
    .bind(now)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn set_snapshot_progress_returning(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    achievement_id: i32,
    value: i32,
    max_progress: i32,
) -> Result<Option<Achievement>> {
    let now = i64::from(ServerTime::now_sec_i32());
    let progress = value.min(max_progress).max(0);
    let finished = value >= max_progress && max_progress > 0;

    let row = sqlx::query_as::<_, Achievement>(
        r#"
        INSERT INTO user_achievements (
            user_id, achievement_id, progress, has_finish, is_new, finish_time, created_at, updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
        ON CONFLICT(user_id, achievement_id) DO UPDATE SET
            progress = MAX(user_achievements.progress, excluded.progress),
            has_finish = MAX(user_achievements.has_finish, excluded.has_finish),
            is_new = CASE
                WHEN user_achievements.has_finish = 0 AND excluded.has_finish = 1 THEN 1
                ELSE user_achievements.is_new
            END,
            finish_time = CASE
                WHEN user_achievements.has_finish = 0 AND excluded.has_finish = 1
                    THEN excluded.finish_time
                ELSE user_achievements.finish_time
            END,
            updated_at = excluded.updated_at
        WHERE excluded.progress > user_achievements.progress
           OR (user_achievements.has_finish = 0 AND excluded.has_finish = 1)
        RETURNING *
        "#,
    )
    .bind(user_id)
    .bind(achievement_id)
    .bind(progress)
    .bind(finished)
    .bind(finished)
    .bind(if finished { now as i32 } else { 0 })
    .bind(now)
    .bind(now)
    .fetch_optional(&mut **tx)
    .await?;

    Ok(row.filter(|achievement| achievement.progress > 0 || achievement.has_finish))
}

pub async fn clear_new_flags(
    pool: &SqlitePool,
    user_id: i64,
    achievement_ids: Vec<i32>,
) -> Result<Vec<Achievement>> {
    if achievement_ids.is_empty() {
        return Ok(Vec::new());
    }

    let mut query =
        QueryBuilder::<Sqlite>::new("UPDATE user_achievements SET is_new = 0, updated_at = ");
    query
        .push_bind(i64::from(ServerTime::now_sec_i32()))
        .push(" WHERE user_id = ")
        .push_bind(user_id)
        .push(" AND is_new = 1 AND achievement_id IN (");
    let mut ids = query.separated(", ");
    for achievement_id in achievement_ids {
        ids.push_bind(achievement_id);
    }
    ids.push_unseparated(") RETURNING *");

    Ok(query.build_query_as().fetch_all(pool).await?)
}

#[cfg(test)]
mod tests;
