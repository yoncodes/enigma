use common::time::ServerTime;
use sqlx::SqlitePool;

use super::{TaskLoopType, TaskType, activity};

pub async fn reset_daily_tasks(pool: &SqlitePool, user_id: i64) -> sqlx::Result<Vec<i32>> {
    let daily_ids = config::configs::get()
        .task_daily
        .iter()
        .filter(|task| task.is_online != 0)
        .map(|task| task.id)
        .collect::<Vec<_>>();
    let bp_daily_ids = config::configs::get()
        .bp_task
        .iter()
        .filter(|task| task.is_online != 0 && task.loop_type == TaskLoopType::Daily.id())
        .map(|task| task.id)
        .collect::<Vec<_>>();

    let reset_ids = reset_task_ids(
        pool,
        user_id,
        vec![
            (TaskType::Daily.id(), daily_ids),
            (TaskType::BattlePass.id(), bp_daily_ids),
        ],
    )
    .await?;
    activity::reset_activity(pool, user_id, TaskType::Daily.id()).await?;
    Ok(reset_ids)
}

pub async fn reset_turnback_return_daily_tasks(
    pool: &SqlitePool,
    user_id: i64,
    turnback_id: i32,
    tables: &config::GameDB,
) -> sqlx::Result<Vec<i32>> {
    const DAILY_RESET_TASK: i32 = 1;

    let ids = tables
        .turnback_task
        .iter()
        .filter(|task| {
            task.turnback_id == turnback_id
                && task.is_online != 0
                && task.turnback_task_type == DAILY_RESET_TASK
        })
        .map(|task| task.id)
        .collect();
    reset_task_ids(pool, user_id, vec![(TaskType::Turnback.id(), ids)]).await
}

pub async fn reset_weekly_tasks(pool: &SqlitePool, user_id: i64) -> sqlx::Result<Vec<i32>> {
    let weekly_ids = config::configs::get()
        .task_weekly
        .iter()
        .filter(|task| task.is_online != 0)
        .map(|task| task.id)
        .collect::<Vec<_>>();
    let weekwalk_ids = config::configs::get()
        .task_weekwalk
        .iter()
        .filter(|task| task.min_type_id == 2)
        .map(|task| task.id)
        .collect::<Vec<_>>();
    let bp_weekly_ids = config::configs::get()
        .bp_task
        .iter()
        .filter(|task| task.is_online != 0 && task.loop_type == TaskLoopType::Weekly.id())
        .map(|task| task.id)
        .collect::<Vec<_>>();
    let act_bp_weekly_ids = config::configs::get()
        .activity233_task
        .iter()
        .filter(|task| task.is_online != 0 && task.loop_type == TaskLoopType::Weekly.id())
        .map(|task| task.id)
        .collect::<Vec<_>>();

    let reset_ids = reset_task_ids(
        pool,
        user_id,
        vec![
            (TaskType::Weekly.id(), weekly_ids),
            (TaskType::WeekWalk.id(), weekwalk_ids),
            (TaskType::BattlePass.id(), bp_weekly_ids),
            (TaskType::ActBp.id(), act_bp_weekly_ids),
        ],
    )
    .await?;
    activity::reset_activity(pool, user_id, TaskType::Weekly.id()).await?;
    Ok(reset_ids)
}

pub(super) async fn set_type_expiry(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
    expiry_time: i32,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE user_tasks SET expiry_time = ? WHERE user_id = ? AND type_id = ?")
        .bind(expiry_time)
        .bind(user_id)
        .bind(task_type.id())
        .execute(pool)
        .await?;
    Ok(())
}

pub(super) async fn set_task_loop_expiry(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
    loop_type: TaskLoopType,
    expiry_time: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "UPDATE user_tasks
         SET expiry_time = ?
         WHERE user_id = ? AND type_id = ? AND min_type_id = ?",
    )
    .bind(expiry_time)
    .bind(user_id)
    .bind(task_type.id())
    .bind(loop_type.id())
    .execute(pool)
    .await?;
    Ok(())
}

pub(super) async fn set_activity_expiry(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
    expiry_time: i32,
) -> sqlx::Result<()> {
    sqlx::query("UPDATE user_task_activity SET expiry_time = ? WHERE user_id = ? AND type_id = ?")
        .bind(expiry_time)
        .bind(user_id)
        .bind(task_type.id())
        .execute(pool)
        .await?;
    Ok(())
}

async fn reset_task_ids(
    pool: &SqlitePool,
    user_id: i64,
    groups: Vec<(i32, Vec<i32>)>,
) -> sqlx::Result<Vec<i32>> {
    let now = ServerTime::now_ms();
    let mut reset_ids = Vec::new();
    for (type_id, task_ids) in groups {
        for task_id in task_ids {
            let result = sqlx::query(
                "UPDATE user_tasks
                 SET progress = 0, has_finished = 0, finish_count = 0, updated_at = ?
                 WHERE user_id = ? AND type_id = ? AND task_id = ?",
            )
            .bind(now)
            .bind(user_id)
            .bind(type_id)
            .bind(task_id)
            .execute(pool)
            .await?;
            if result.rows_affected() != 0 {
                reset_ids.push(task_id);
            }
        }
    }

    reset_ids.sort_unstable();
    reset_ids.dedup();
    Ok(reset_ids)
}
