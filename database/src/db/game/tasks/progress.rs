use crate::models::game::tasks::UserTask;
use common::time::ServerTime;
use sqlx::{Sqlite, SqlitePool, Transaction};

use super::super::battle_pass;
use super::{
    TaskLoopType, TaskType, claimable_tasks, current_battle_pass_id, ensure_tasks_for_type,
    get_by_id, get_by_type_and_id, max_finish_count, set_activity_expiry, set_task_loop_expiry,
    set_type_expiry, weekwalk, weekwalk_v2,
};

pub async fn finish_task(
    pool: &SqlitePool,
    user_id: i64,
    task_id: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = get_by_id(pool, user_id, task_id).await? else {
        return Ok(None);
    };
    let mut tx = pool.begin().await?;
    let task = finish_task_in_transaction(&mut tx, &task).await?;
    tx.commit().await?;
    Ok(task)
}

pub async fn finish_task_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    task: &UserTask,
) -> sqlx::Result<Option<UserTask>> {
    if !task.has_finished || task.finish_count >= max_finish_count(task.type_id, task.task_id) {
        return Ok(None);
    }
    if task.type_id == TaskType::WeekWalk.id()
        && !weekwalk::task_applies_in_transaction(tx, task.user_id, task.task_id).await?
    {
        return Ok(None);
    }
    if task.type_id == TaskType::WeekWalkVer2.id()
        && !weekwalk_v2::task_applies_in_transaction(tx, task.user_id, task.task_id).await?
    {
        return Ok(None);
    }
    let now = ServerTime::now_ms();
    let result = sqlx::query(
        "UPDATE user_tasks SET finish_count = finish_count + 1, has_finished = 0, updated_at = ?
         WHERE user_id = ? AND type_id = ? AND task_id = ? AND finish_count = ?",
    )
    .bind(now)
    .bind(task.user_id)
    .bind(task.type_id)
    .bind(task.task_id)
    .bind(task.finish_count)
    .execute(&mut **tx)
    .await?;
    if result.rows_affected() != 1 {
        return Ok(None);
    }
    let mut updated = task.clone();
    updated.finish_count += 1;
    updated.has_finished = false;
    updated.updated_at = now;
    Ok(Some(updated))
}

pub async fn finish_tasks_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    tasks: &[UserTask],
) -> sqlx::Result<Option<Vec<UserTask>>> {
    let mut updated = Vec::with_capacity(tasks.len());
    for task in tasks {
        let Some(task) = finish_task_in_transaction(tx, task).await? else {
            return Ok(None);
        };
        updated.push(task);
    }
    Ok(Some(updated))
}

pub async fn finish_all(
    pool: &SqlitePool,
    user_id: i64,
    type_id: i32,
    min_type_id: Option<i32>,
    activity_id: Option<i32>,
    task_ids: Vec<i32>,
) -> sqlx::Result<Vec<UserTask>> {
    let claimable =
        claimable_tasks(pool, user_id, type_id, min_type_id, activity_id, task_ids).await?;
    let now = ServerTime::now_ms();

    for task in &claimable {
        sqlx::query(
            "UPDATE user_tasks
             SET finish_count = finish_count + 1, has_finished = 0, updated_at = ?
             WHERE user_id = ? AND type_id = ? AND task_id = ?",
        )
        .bind(now)
        .bind(user_id)
        .bind(task.type_id)
        .bind(task.task_id)
        .execute(pool)
        .await?;
    }

    Ok(claimable
        .into_iter()
        .map(|mut task| {
            task.finish_count += 1;
            task.has_finished = false;
            task.updated_at = now;
            task
        })
        .collect())
}

pub async fn read_task(
    pool: &SqlitePool,
    user_id: i64,
    task_id: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = get_by_id(pool, user_id, task_id).await? else {
        return Ok(None);
    };

    let now = ServerTime::now_ms();
    let has_finished = task.finish_count < max_finish_count(task.type_id, task.task_id);
    sqlx::query(
        "UPDATE user_tasks
         SET progress = CASE WHEN progress < 1 THEN 1 ELSE progress END,
             has_finished = ?,
             updated_at = ?
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(has_finished)
    .bind(now)
    .bind(user_id)
    .bind(task.type_id)
    .bind(task_id)
    .execute(pool)
    .await?;

    get_by_id(pool, user_id, task_id).await
}

pub async fn set_progress(
    pool: &SqlitePool,
    user_id: i64,
    type_id: i32,
    task_id: i32,
    progress: i32,
    has_finished: bool,
) -> sqlx::Result<()> {
    let now = ServerTime::now_ms();
    sqlx::query(
        "UPDATE user_tasks
         SET progress = ?, has_finished = ?, updated_at = ?
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(progress)
    .bind(has_finished)
    .bind(now)
    .bind(user_id)
    .bind(type_id)
    .bind(task_id)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn sync_progress(
    pool: &SqlitePool,
    user_id: i64,
    type_id: i32,
    task_id: i32,
    progress: i32,
    max_progress: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = get_by_type_and_id(pool, user_id, type_id, task_id).await? else {
        return Ok(None);
    };
    let max_progress = max_progress.max(1);
    let progress = progress.clamp(0, max_progress);
    let has_finished =
        progress >= max_progress && task.finish_count < max_finish_count(type_id, task_id);
    if progress == task.progress && has_finished == task.has_finished {
        return Ok(None);
    }

    set_progress(pool, user_id, type_id, task_id, progress, has_finished).await?;
    get_by_type_and_id(pool, user_id, type_id, task_id).await
}

pub async fn sync_login_tasks(
    pool: &SqlitePool,
    user_id: i64,
    is_new_day: bool,
) -> sqlx::Result<Vec<UserTask>> {
    ensure_tasks_for_type(pool, user_id, TaskType::ActBp).await?;
    let now = ServerTime::now_ms();
    let daily_expiry = ServerTime::next_daily_refresh_sec(now);
    let weekly_expiry = ServerTime::next_weekly_refresh_sec(now);
    set_type_expiry(pool, user_id, TaskType::Daily, daily_expiry).await?;
    set_type_expiry(pool, user_id, TaskType::Weekly, weekly_expiry).await?;
    set_type_expiry(pool, user_id, TaskType::WeekWalk, weekly_expiry).await?;
    set_task_loop_expiry(
        pool,
        user_id,
        TaskType::ActBp,
        TaskLoopType::Weekly,
        weekly_expiry,
    )
    .await?;
    set_task_loop_expiry(pool, user_id, TaskType::ActBp, TaskLoopType::Permanent, 0).await?;
    set_activity_expiry(pool, user_id, TaskType::Daily, daily_expiry).await?;
    set_activity_expiry(pool, user_id, TaskType::Weekly, weekly_expiry).await?;
    set_activity_expiry(pool, user_id, TaskType::WeekWalk, weekly_expiry).await?;

    let bp_id = current_battle_pass_id();
    let include_bp = match bp_id {
        Some(bp_id) => !battle_pass::score_maxed(pool, user_id, bp_id).await?,
        None => false,
    };
    let mut updated = Vec::new();
    for target in login_task_targets(bp_id.filter(|_| include_bp)) {
        let Some(task) = get_by_type_and_id(pool, user_id, target.type_id, target.task_id).await?
        else {
            continue;
        };

        let max_progress = target.max_progress.max(1);
        let progress = if is_new_day {
            task.progress + 1
        } else {
            task.progress.max(1)
        }
        .min(max_progress);
        let has_finished = progress >= max_progress
            && task.finish_count < max_finish_count(target.type_id, target.task_id);

        if progress == task.progress && has_finished == task.has_finished {
            continue;
        }

        set_progress(
            pool,
            user_id,
            target.type_id,
            target.task_id,
            progress,
            has_finished,
        )
        .await?;

        if let Some(task) =
            get_by_type_and_id(pool, user_id, target.type_id, target.task_id).await?
        {
            updated.push(task);
        }
    }

    Ok(updated)
}

fn login_task_targets(bp_id: Option<i32>) -> Vec<LoginTaskTarget> {
    let tables = config::configs::get();
    let mut targets = Vec::new();

    targets.extend(
        tables
            .online_daily_tasks()
            .filter(|task| task.listener_type == "LoginDays")
            .map(|task| LoginTaskTarget::new(TaskType::Daily, task.id, task.max_progress)),
    );
    targets.extend(
        tables
            .online_weekly_tasks()
            .filter(|task| task.listener_type == "LoginDays")
            .map(|task| LoginTaskTarget::new(TaskType::Weekly, task.id, task.max_progress)),
    );

    if let Some(bp_id) = bp_id {
        targets.extend(
            tables
                .battle_pass_tasks(bp_id)
                .filter(|task| task.is_online != 0 && task.listener_type == "LoginDays")
                .map(|task| LoginTaskTarget::new(TaskType::BattlePass, task.id, task.max_progress)),
        );
        targets.extend(
            tables
                .activity214_task
                .iter()
                .filter(|task| {
                    task.bp_id == bp_id && task.is_online != 0 && task.listener_type == "LoginDays"
                })
                .map(|task| LoginTaskTarget::new(TaskType::BpOperAct, task.id, task.max_progress)),
        );
    }
    targets.extend(
        tables
            .activity125_task
            .iter()
            .filter(|task| task.is_online != 0 && task.listener_type == "LoginDays")
            .map(|task| LoginTaskTarget::new(TaskType::Activity125, task.id, task.max_progress)),
    );
    targets.extend(
        tables
            .activity233_task
            .iter()
            .filter(|task| task.is_online != 0 && task.listener_type == "LoginDays")
            .map(|task| LoginTaskTarget::new(TaskType::ActBp, task.id, task.max_progress)),
    );

    targets
}

struct LoginTaskTarget {
    type_id: i32,
    task_id: i32,
    max_progress: i32,
}

impl LoginTaskTarget {
    fn new(task_type: TaskType, task_id: i32, max_progress: i32) -> Self {
        Self {
            type_id: task_type.id(),
            task_id,
            max_progress,
        }
    }
}

pub(super) async fn add_progress_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    type_id: i32,
    task_id: i32,
    delta: i32,
    max_progress: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(user_id)
    .bind(type_id)
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };

    let max_progress = max_progress.max(1);
    let progress = (task.progress + delta.max(1)).min(max_progress);
    update_task_progress_in_transaction(tx, task, progress, max_progress).await
}

pub(super) async fn ensure_min_progress_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    type_id: i32,
    task_id: i32,
    target_progress: i32,
    max_progress: i32,
) -> sqlx::Result<Option<UserTask>> {
    let Some(task) = sqlx::query_as::<_, UserTask>(
        "SELECT user_id, type_id, task_id, progress, has_finished, finish_count,
                expiry_time, min_type_id, activity_id, created_at, updated_at
         FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(user_id)
    .bind(type_id)
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await?
    else {
        return Ok(None);
    };

    let max_progress = max_progress.max(1);
    let progress = task.progress.max(target_progress).min(max_progress);
    update_task_progress_in_transaction(tx, task, progress, max_progress).await
}

async fn update_task_progress_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    task: UserTask,
    progress: i32,
    max_progress: i32,
) -> sqlx::Result<Option<UserTask>> {
    let user_id = task.user_id;
    let type_id = task.type_id;
    let task_id = task.task_id;
    let has_finished =
        progress >= max_progress && task.finish_count < max_finish_count(type_id, task_id);
    if progress == task.progress && has_finished == task.has_finished {
        return Ok(None);
    }

    let now = ServerTime::now_ms();
    sqlx::query(
        "UPDATE user_tasks SET progress = ?, has_finished = ?, updated_at = ?
         WHERE user_id = ? AND type_id = ? AND task_id = ?",
    )
    .bind(progress)
    .bind(has_finished)
    .bind(now)
    .bind(user_id)
    .bind(type_id)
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
    .bind(type_id)
    .bind(task_id)
    .fetch_optional(&mut **tx)
    .await
}
