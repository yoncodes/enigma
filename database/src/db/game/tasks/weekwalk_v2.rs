use crate::models::game::tasks::UserTask;
use common::time::ServerTime;
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::{TaskType, ensure_tasks_for_type_in_transaction, max_finish_count};

pub async fn sync_weekwalk_v2_tasks(
    pool: &SqlitePool,
    user_id: i64,
) -> sqlx::Result<Vec<UserTask>> {
    let mut tx = pool.begin().await?;
    let updated = sync_weekwalk_v2_tasks_in_transaction(&mut tx, user_id).await?;
    tx.commit().await?;
    Ok(updated)
}

pub(crate) async fn sync_weekwalk_v2_tasks_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> sqlx::Result<Vec<UserTask>> {
    ensure_tasks_for_type_in_transaction(tx, user_id, TaskType::WeekWalkVer2).await?;
    let season: Option<(i32, i64)> =
        sqlx::query_as("SELECT time_id, end_time FROM user_weekwalk_v2_info WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;
    let tables = config::configs::get();
    let (issue_id, expiry_sec) = match season {
        Some((time_id, end_time)) => {
            let issue_id = tables
                .weekwalk_ver2_time
                .iter()
                .find(|row| row.time_id == time_id)
                .map(|row| row.issue_id);
            let expiry_sec = i32::try_from(end_time / 1000).unwrap_or(0);
            (issue_id, expiry_sec)
        }
        None => (None, 0),
    };
    let cups: Vec<(i32, i32)> =
        sqlx::query_as("SELECT layer_id, result FROM user_weekwalk_v2_cups WHERE user_id = ?")
            .bind(user_id)
            .fetch_all(&mut **tx)
            .await?;

    let mut updated = Vec::new();
    for task in tables
        .task_weekwalk_ver2
        .iter()
        .filter(|task| task.is_online != 0)
    {
        if !period_applies(&task.periods, issue_id).map_err(|reason| {
            sqlx::Error::Protocol(format!(
                "invalid Weekwalk v2 task {} periods {:?}: {reason}",
                task.id, task.periods
            ))
        })? {
            continue;
        }
        let progress = task_progress(&task.listener_type, &task.listener_param, &cups, tables)
            .map_err(|reason| {
                sqlx::Error::Protocol(format!(
                    "invalid Weekwalk v2 task {} listener {:?} params {:?}: {reason}",
                    task.id, task.listener_type, task.listener_param
                ))
            })?;
        if let Some(row) = sync_progress(
            tx,
            user_id,
            task.id,
            progress,
            task.max_progress,
            expiry_sec,
        )
        .await?
        {
            updated.push(row);
        }
    }

    Ok(updated)
}

pub(crate) async fn reset_weekwalk_v2_tasks_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    end_time_ms: i64,
) -> sqlx::Result<()> {
    let now = ServerTime::now_ms();
    let expiry_sec = i32::try_from(end_time_ms / 1000).unwrap_or(0);
    sqlx::query(
        "UPDATE user_tasks
         SET progress = 0, has_finished = 0, finish_count = 0, expiry_time = ?, updated_at = ?
         WHERE user_id = ? AND type_id = ?",
    )
    .bind(expiry_sec)
    .bind(now)
    .bind(user_id)
    .bind(TaskType::WeekWalkVer2.id())
    .execute(&mut **tx)
    .await?;
    Ok(())
}

pub(super) async fn task_applies_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    task_id: i32,
) -> sqlx::Result<bool> {
    let tables = config::configs::get();
    let Some(task) = tables
        .task_weekwalk_ver2
        .get(task_id)
        .filter(|task| task.is_online != 0)
    else {
        return Ok(false);
    };
    let time_id: Option<i32> =
        sqlx::query_scalar("SELECT time_id FROM user_weekwalk_v2_info WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;
    let issue_id = time_id.and_then(|time_id| {
        tables
            .weekwalk_ver2_time
            .iter()
            .find(|row| row.time_id == time_id)
            .map(|row| row.issue_id)
    });
    period_applies(&task.periods, issue_id).map_err(|reason| {
        sqlx::Error::Protocol(format!(
            "invalid Weekwalk v2 task {} periods {:?}: {reason}",
            task.id, task.periods
        ))
    })
}

fn period_applies(raw: &str, issue_id: Option<i32>) -> Result<bool, String> {
    if raw.is_empty() {
        return Ok(true);
    }
    let periods = raw
        .split('#')
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let [start, end] = periods.as_slice() else {
        return Err("expected start and end periods".into());
    };
    if start > end {
        return Err("start period exceeds end period".into());
    }
    Ok(issue_id.is_some_and(|issue_id| (*start..=*end).contains(&issue_id)))
}

async fn sync_progress(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    task_id: i32,
    progress: i32,
    max_progress: i32,
    expiry_sec: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(user_id)
    .bind(TaskType::WeekWalkVer2.id())
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };
    let max_progress = max_progress.max(1);
    let progress = progress.clamp(0, max_progress);
    let has_finished = progress >= max_progress
        && task.finish_count < max_finish_count(TaskType::WeekWalkVer2.id(), task_id);
    if progress == task.progress
        && has_finished == task.has_finished
        && expiry_sec == task.expiry_time
    {
        return Ok(None);
    }
    sqlx::query(
        "UPDATE user_tasks SET progress = ?, has_finished = ?, expiry_time = ?, updated_at = ?
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(progress)
    .bind(has_finished)
    .bind(expiry_sec)
    .bind(ServerTime::now_ms())
    .bind(user_id)
    .bind(TaskType::WeekWalkVer2.id())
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
    .bind(TaskType::WeekWalkVer2.id())
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await
}

fn task_progress(
    listener: &str,
    raw_params: &str,
    cups: &[(i32, i32)],
    tables: &config::GameDB,
) -> Result<i32, String> {
    let params = raw_params
        .split('#')
        .map(str::parse::<i32>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    match listener {
        "WeekwalkVer2LayerCup" => {
            let [layer, min_result, max_result] = params.as_slice() else {
                return Err("expected layer, min_result, max_result".into());
            };
            let count = cups
                .iter()
                .filter(|&&(layer_id, result)| {
                    (*min_result..=*max_result).contains(&result)
                        && tables
                            .weekwalk_ver2
                            .get(layer_id)
                            .is_some_and(|cfg| cfg.layer == *layer)
                })
                .count();
            Ok(i32::try_from(count).unwrap_or(i32::MAX))
        }
        "WeekwalkVer2SeasonCup" => {
            let [min_result, max_result] = params.as_slice() else {
                return Err("expected min_result, max_result".into());
            };
            let count = cups
                .iter()
                .filter(|&&(_, result)| (*min_result..=*max_result).contains(&result))
                .count();
            Ok(i32::try_from(count).unwrap_or(i32::MAX))
        }
        _ => Err(format!("unsupported listener {listener:?}")),
    }
}
