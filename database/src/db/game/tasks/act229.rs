use crate::models::game::tasks::UserTask;
use common::time::ServerTime;
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::collections::HashMap;

use super::{TaskType, ensure_tasks_for_type_in_transaction, max_finish_count};

pub async fn sync_act229_tasks(
    pool: &SqlitePool,
    user_id: i64,
    activity_id: Option<i32>,
) -> sqlx::Result<Vec<UserTask>> {
    let mut tx = pool.begin().await?;
    let updated = sync_act229_tasks_in_transaction(&mut tx, user_id, activity_id).await?;
    tx.commit().await?;
    Ok(updated)
}

pub(crate) async fn sync_act229_tasks_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    activity_id: Option<i32>,
) -> sqlx::Result<Vec<UserTask>> {
    ensure_tasks_for_type_in_transaction(tx, user_id, TaskType::Activity229).await?;

    let rows: Vec<(i32, i32, i32)> = match activity_id {
        Some(activity_id) => {
            sqlx::query_as(
                "SELECT activity_id, stage_id, star
                 FROM user_activity229_stages
                 WHERE user_id = ? AND activity_id = ?",
            )
            .bind(user_id)
            .bind(activity_id)
            .fetch_all(&mut **tx)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT activity_id, stage_id, star
                 FROM user_activity229_stages
                 WHERE user_id = ?",
            )
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?
        }
    };

    let mut stars_by_activity = HashMap::<i32, HashMap<i32, i32>>::new();
    for (act_id, stage_id, star) in rows {
        stars_by_activity
            .entry(act_id)
            .or_default()
            .insert(stage_id, star.max(0));
    }

    let tables = config::configs::get();
    let mut updated = Vec::new();
    for task in tables
        .activity229_task
        .iter()
        .filter(|task| task.is_online != 0 && activity_id.is_none_or(|id| task.activity_id == id))
    {
        let progress = task_progress(
            &task.listener_type,
            &task.listener_param,
            &stars_by_activity,
            tables,
        )
        .map_err(|reason| {
            sqlx::Error::Protocol(format!(
                "invalid Act229 task {} listener {:?} params {:?}: {reason}",
                task.id, task.listener_type, task.listener_param
            ))
        })?;
        if let Some(row) = sync_progress(tx, user_id, task.id, progress, task.max_progress).await? {
            updated.push(row);
        }
    }

    Ok(updated)
}

async fn sync_progress(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    task_id: i32,
    progress: i32,
    max_progress: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(user_id)
    .bind(TaskType::Activity229.id())
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };
    let max_progress = max_progress.max(1);
    let next_progress = task.progress.max(progress.clamp(0, max_progress));
    let has_finished = next_progress >= max_progress
        && task.finish_count < max_finish_count(TaskType::Activity229.id(), task_id);
    if next_progress == task.progress && has_finished == task.has_finished {
        return Ok(None);
    }
    sqlx::query(
        "UPDATE user_tasks SET progress = ?, has_finished = ?, updated_at = ?
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(next_progress)
    .bind(has_finished)
    .bind(ServerTime::now_ms())
    .bind(user_id)
    .bind(TaskType::Activity229.id())
    .bind(task_id)
    .execute(&mut **tx)
    .await?;
    sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(user_id)
    .bind(TaskType::Activity229.id())
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await
}

fn task_progress(
    listener: &str,
    raw_params: &str,
    stars_by_activity: &HashMap<i32, HashMap<i32, i32>>,
    tables: &config::GameDB,
) -> Result<i32, String> {
    let params = raw_params
        .split('#')
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    match listener {
        "Act229Star" => {
            let [activity_id] = params.as_slice() else {
                return Err("expected activity_id".into());
            };
            let total = stars_by_activity
                .get(activity_id)
                .map(|stages| stages.values().copied().sum::<i32>())
                .unwrap_or_default();
            Ok(total)
        }
        "Act229EpisodeStar" => {
            let [activity_id, stage_id] = params.as_slice() else {
                return Err("expected activity_id and stage_id".into());
            };
            let star = stars_by_activity
                .get(activity_id)
                .and_then(|stages| stages.get(stage_id).copied())
                .unwrap_or_default();
            Ok(star)
        }
        "Act229PerEpisodeStar" => {
            let [activity_id, min_each_star, min_high_count, high_star] = params.as_slice() else {
                return Err(
                    "expected activity_id, min_each_star, min_high_count, high_star".into(),
                );
            };
            let configured_stages = tables
                .activity229_episode
                .iter()
                .filter(|row| row.activity_id == *activity_id)
                .map(|row| row.stage)
                .collect::<Vec<_>>();
            if configured_stages.is_empty() {
                return Ok(0);
            }
            let stages = stars_by_activity.get(activity_id);
            let all_meet_min = configured_stages.iter().all(|stage_id| {
                stages
                    .and_then(|map| map.get(stage_id).copied())
                    .unwrap_or_default()
                    >= *min_each_star
            });
            let high_count = configured_stages
                .iter()
                .filter(|stage_id| {
                    stages
                        .and_then(|map| map.get(stage_id).copied())
                        .unwrap_or_default()
                        >= *high_star
                })
                .count();
            Ok(i32::from(
                all_meet_min
                    && high_count >= usize::try_from((*min_high_count).max(0)).unwrap_or(0),
            ))
        }
        _ => Err(format!("unsupported listener {listener:?}")),
    }
}
