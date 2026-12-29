use crate::models::game::tasks::UserTask;
use sqlx::SqlitePool;

use super::{TaskType, max_finish_count};

pub async fn list_by_types(
    pool: &SqlitePool,
    user_id: i64,
    type_ids: Vec<i32>,
) -> sqlx::Result<Vec<UserTask>> {
    if type_ids.is_empty() {
        return sqlx::query_as::<_, UserTask>(
            "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                    expiry_time, min_type_id, activity_id, created_at, updated_at
             FROM user_tasks
             WHERE user_id = ?
             ORDER BY type_id, task_id",
        )
        .bind(user_id)
        .fetch_all(pool)
        .await;
    }

    let placeholders = std::iter::repeat_n("?", type_ids.len())
        .collect::<Vec<_>>()
        .join(",");
    let sql = format!(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id IN ({})
         ORDER BY type_id, task_id",
        placeholders
    );
    let mut query = sqlx::query_as::<_, UserTask>(&sql).bind(user_id);
    for type_id in type_ids {
        query = query.bind(type_id);
    }
    query.fetch_all(pool).await
}

pub async fn list_battle_pass(
    pool: &SqlitePool,
    user_id: i64,
    bp_id: i32,
) -> sqlx::Result<Vec<UserTask>> {
    sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND activity_id = ?
         ORDER BY min_type_id, task_id",
    )
    .bind(user_id)
    .bind(TaskType::BattlePass.id())
    .bind(bp_id)
    .fetch_all(pool)
    .await
}

pub async fn list_act_bp(
    pool: &SqlitePool,
    user_id: i64,
    activity_id: i32,
) -> sqlx::Result<Vec<UserTask>> {
    sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND activity_id = ?
         ORDER BY min_type_id, task_id",
    )
    .bind(user_id)
    .bind(TaskType::ActBp.id())
    .bind(activity_id)
    .fetch_all(pool)
    .await
}

pub async fn list_turnback(
    pool: &SqlitePool,
    user_id: i64,
    turnback_id: i32,
) -> sqlx::Result<Vec<UserTask>> {
    sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND activity_id = ?
         ORDER BY min_type_id, task_id",
    )
    .bind(user_id)
    .bind(TaskType::Turnback.id())
    .bind(turnback_id)
    .fetch_all(pool)
    .await
}

pub async fn claimable_expiry(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
) -> sqlx::Result<Option<i32>> {
    Ok(
        claimable_tasks(pool, user_id, task_type.id(), None, None, Vec::new())
            .await?
            .into_iter()
            .map(|task| task.expiry_time)
            .max(),
    )
}

pub async fn has_claimable_type(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
) -> sqlx::Result<bool> {
    Ok(
        !claimable_tasks(pool, user_id, task_type.id(), None, None, Vec::new())
            .await?
            .is_empty(),
    )
}

pub async fn has_claimable_activity(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
    activity_id: i32,
) -> sqlx::Result<bool> {
    Ok(!claimable_tasks(
        pool,
        user_id,
        task_type.id(),
        None,
        Some(activity_id),
        Vec::new(),
    )
    .await?
    .is_empty())
}

pub async fn get_by_id(
    pool: &SqlitePool,
    user_id: i64,
    task_id: i32,
) -> sqlx::Result<Option<UserTask>> {
    sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND task_id = ?
         ORDER BY type_id
         LIMIT 1",
    )
    .bind(user_id)
    .bind(task_id)
    .fetch_optional(pool)
    .await
}

pub(super) async fn get_by_type_and_id(
    pool: &SqlitePool,
    user_id: i64,
    type_id: i32,
    task_id: i32,
) -> sqlx::Result<Option<UserTask>> {
    sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(user_id)
    .bind(type_id)
    .bind(task_id)
    .fetch_optional(pool)
    .await
}

pub async fn claimable_tasks(
    pool: &SqlitePool,
    user_id: i64,
    type_id: i32,
    min_type_id: Option<i32>,
    activity_id: Option<i32>,
    task_ids: Vec<i32>,
) -> sqlx::Result<Vec<UserTask>> {
    let mut sql = String::from(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND has_finished = 1",
    );
    if min_type_id.is_some() {
        sql.push_str(" AND min_type_id = ?");
    }
    if activity_id.is_some() {
        sql.push_str(" AND activity_id = ?");
    }
    if !task_ids.is_empty() {
        sql.push_str(" AND task_id IN (");
        sql.push_str(
            &std::iter::repeat_n("?", task_ids.len())
                .collect::<Vec<_>>()
                .join(","),
        );
        sql.push(')');
    }
    sql.push_str(" ORDER BY task_id");

    let mut query = sqlx::query_as::<_, UserTask>(&sql)
        .bind(user_id)
        .bind(type_id);
    if let Some(min_type_id) = min_type_id {
        query = query.bind(min_type_id);
    }
    if let Some(activity_id) = activity_id {
        query = query.bind(activity_id);
    }
    for task_id in task_ids {
        query = query.bind(task_id);
    }
    let tasks = query.fetch_all(pool).await?;
    Ok(tasks
        .into_iter()
        .filter(|task| task.finish_count < max_finish_count(task.type_id, task.task_id))
        .collect())
}
