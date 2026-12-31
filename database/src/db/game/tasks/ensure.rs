use common::time::ServerTime;
use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};

use super::{ConfigTask, NewTask, TaskLoopType, TaskType, current_battle_pass_id, parse_time};

pub async fn ensure_tasks_for_type(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    ensure_tasks_for_type_in_transaction(&mut tx, user_id, task_type).await?;
    tx.commit().await
}

pub(super) async fn ensure_tasks_for_type_in_transaction(
    pool: &mut SqliteConnection,
    user_id: i64,
    task_type: TaskType,
) -> sqlx::Result<()> {
    let tables = config::configs::get();

    match task_type {
        TaskType::Daily => {
            for task in tables.online_daily_tasks() {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, task.activity_id, 0),
                )
                .await?;
            }
        }
        TaskType::Weekly => {
            for task in tables.online_weekly_tasks() {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, task.activity_id, 0),
                )
                .await?;
            }
        }
        TaskType::Achievement => {
            for task in tables
                .task_achievement
                .iter()
                .filter(|task| task.is_online != 0)
            {
                ensure_task(pool, NewTask::new(user_id, task_type.id(), task.id, 0, 0)).await?;
            }
        }
        TaskType::Novice => {
            for task in tables.online_guide_tasks() {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, 0, task.min_type_id),
                )
                .await?;
            }
        }
        TaskType::Room => {
            for task in tables.online_room_tasks() {
                ensure_task(pool, NewTask::new(user_id, task_type.id(), task.id, 0, 0)).await?;
            }
        }
        TaskType::WeekWalk => {
            for task in tables.task_weekwalk.iter() {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, 0, task.min_type_id),
                )
                .await?;
            }
        }
        TaskType::WeekWalkVer2 => {
            for task in tables
                .task_weekwalk_ver2
                .iter()
                .filter(|task| task.is_online != 0)
            {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, 0, task.min_type_id),
                )
                .await?;
            }
        }
        TaskType::Activity106 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity106_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Activity109 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity109_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Explore => {
            for task in tables
                .task_explore
                .iter()
                .filter(|task| task.is_online != 0)
            {
                ensure_task(pool, NewTask::new(user_id, task_type.id(), task.id, 0, 0)).await?;
            }
        }
        TaskType::Tower => {
            for task in tables.tower_task.iter().filter(|task| task.is_online != 0) {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, task.activity_id, 0),
                )
                .await?;
            }
        }
        TaskType::StoreLinkPackage => {
            for task in tables.store_charge_conditional.iter() {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.goods_id, 0, 0),
                )
                .await?;
            }
        }
        TaskType::TowerCompose => {
            let now_sec = ServerTime::now_sec_i32();
            for task in tables.tower_compose_task.iter().filter(|task| {
                if task.is_online == 0 {
                    return false;
                }
                if task.start_time.trim().is_empty() && task.end_time.trim().is_empty() {
                    return true;
                }
                let starts_ok = task.start_time.trim().is_empty()
                    || ServerTime::config_datetime_sec(&task.start_time)
                        .is_some_and(|start| now_sec >= start);
                let ends_ok = task.end_time.trim().is_empty()
                    || ServerTime::config_datetime_sec(&task.end_time)
                        .is_some_and(|end| now_sec <= end);
                starts_ok && ends_ok
            }) {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, 0, task.min_type_id),
                )
                .await?;
            }
        }
        TaskType::Season => {
            for task in tables.online_season_tasks() {
                ensure_task(
                    pool,
                    NewTask::new(
                        user_id,
                        task_type.id(),
                        task.id,
                        task.season_id,
                        task.min_type_id,
                    ),
                )
                .await?;
            }
        }
        TaskType::ActivityDungeon => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity113_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::BattlePass => {
            if let Some(bp_id) = current_battle_pass_id() {
                ensure_battle_pass_tasks_in_transaction(pool, user_id, bp_id).await?;
            }
        }
        TaskType::Activity119 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity119_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::ActivityShow => {
            for task in tables
                .task_activity_show
                .iter()
                .filter(|task| task.is_online != 0)
            {
                ensure_task(
                    pool,
                    NewTask::new(user_id, task_type.id(), task.id, task.activity_id, 0),
                )
                .await?;
            }
        }
        TaskType::Activity125 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity125_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Activity128 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity128_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Activity180 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity180_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Activity189 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity189_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Activity194 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity194_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::AssassinOutside => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .assassin_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Odyssey => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .odyssey_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::VersionActivity => {
            let current_version = tables
                .copost_version_task
                .iter()
                .map(|task| task.version_id)
                .max();
            if let Some(current_version) = current_version {
                sqlx::query(
                    "DELETE FROM user_tasks
                     WHERE user_id = ? AND type_id = ? AND activity_id != ?",
                )
                .bind(user_id)
                .bind(task_type.id())
                .bind(current_version)
                .execute(&mut *pool)
                .await?;
            } else {
                sqlx::query("DELETE FROM user_tasks WHERE user_id = ? AND type_id = ?")
                    .bind(user_id)
                    .bind(task_type.id())
                    .execute(&mut *pool)
                    .await?;
            }
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .copost_version_task
                    .iter()
                    .filter(|task| Some(task.version_id) == current_version)
                    .map(|task| ConfigTask::online(task.id, 1, task.version_id)),
            )
            .await?;
        }
        TaskType::Activity210 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity210_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::BpOperAct => {
            if let Some(bp_id) = current_battle_pass_id() {
                ensure_bp_oper_act_tasks_in_transaction(pool, user_id, bp_id).await?;
            }
        }
        TaskType::ActBp => {
            let weekly_expiry = ServerTime::next_weekly_refresh_sec(ServerTime::now_ms());
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables.activity233_task.iter().map(|task| {
                    ConfigTask::act_bp(
                        task.id,
                        task.is_online,
                        task.activity_id,
                        task.loop_type,
                        weekly_expiry,
                    )
                }),
            )
            .await?;
        }
        TaskType::Activity220 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity220_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::Activity229 => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables
                    .activity229_task
                    .iter()
                    .map(|task| ConfigTask::online(task.id, task.is_online, task.activity_id)),
            )
            .await?;
        }
        TaskType::MiniParty => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables.activity223_task.iter().map(|task| {
                    ConfigTask::looped(task.id, task.is_online, task.activity_id, task.loop_type)
                }),
            )
            .await?;
        }
        TaskType::ObserverBox => {
            ensure_config_tasks(
                pool,
                user_id,
                task_type.id(),
                tables.activity226_task.iter().map(|task| {
                    ConfigTask::looped(task.id, task.is_online, task.activity_id, task.loop_type)
                }),
            )
            .await?;
        }
        TaskType::Turnback => {}
        TaskType::CopostCatch => {
            for task in tables
                .copost_catch_task
                .iter()
                .filter(|task| task.is_online != 0)
            {
                ensure_task(pool, NewTask::new(user_id, task_type.id(), task.id, 0, 0)).await?;
            }
        }
        TaskType::Sonnet => {
            for task in tables.sonnet_task.iter().filter(|task| task.is_online != 0) {
                ensure_task(pool, NewTask::new(user_id, task_type.id(), task.id, 0, 0)).await?;
            }
        }
        TaskType::NecrologistStory => {
            for task in tables
                .hero_story_task
                .iter()
                .filter(|task| task.is_online != 0)
            {
                ensure_task(
                    pool,
                    NewTask::new(
                        user_id,
                        task_type.id(),
                        task.id,
                        task.activity_id,
                        task.story_id,
                    ),
                )
                .await?;
            }
        }
    }

    Ok(())
}

pub(crate) async fn seed_configured_tasks_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> sqlx::Result<()> {
    for task_type in TaskType::all() {
        ensure_tasks_for_type_in_transaction(&mut *tx, user_id, *task_type).await?;
    }
    Ok(())
}

pub async fn ensure_turnback_tasks(
    pool: &SqlitePool,
    user_id: i64,
    turnback_id: i32,
    tables: &config::GameDB,
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    ensure_turnback_tasks_in_transaction(&mut tx, user_id, turnback_id, tables).await?;
    tx.commit().await
}

async fn ensure_turnback_tasks_in_transaction(
    conn: &mut SqliteConnection,
    user_id: i64,
    turnback_id: i32,
    tables: &config::GameDB,
) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND activity_id != ?",
    )
    .bind(user_id)
    .bind(TaskType::Turnback.id())
    .bind(turnback_id)
    .execute(&mut *conn)
    .await?;

    for task in tables
        .turnback_task
        .iter()
        .filter(|task| task.turnback_id == turnback_id && task.is_online != 0)
    {
        ensure_task(
            conn,
            NewTask {
                user_id,
                task_type_id: TaskType::Turnback.id(),
                task_id: task.id,
                expiry_time: 0,
                min_type_id: TaskLoopType::from_id(task.loop_type)
                    .map(TaskLoopType::id)
                    .unwrap_or(task.loop_type),
                activity_id: task.turnback_id,
            },
        )
        .await?;
    }

    Ok(())
}

pub async fn ensure_battle_pass_tasks(
    pool: &SqlitePool,
    user_id: i64,
    bp_id: i32,
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    ensure_battle_pass_tasks_in_transaction(&mut tx, user_id, bp_id).await?;
    tx.commit().await
}

pub async fn ensure_bp_oper_act_tasks(
    pool: &SqlitePool,
    user_id: i64,
    bp_id: i32,
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    ensure_bp_oper_act_tasks_in_transaction(&mut tx, user_id, bp_id).await?;
    tx.commit().await
}

pub(super) async fn ensure_bp_oper_act_tasks_in_transaction(
    conn: &mut SqliteConnection,
    user_id: i64,
    bp_id: i32,
) -> sqlx::Result<()> {
    ensure_config_tasks(
        conn,
        user_id,
        TaskType::BpOperAct.id(),
        config::configs::get()
            .activity214_task
            .iter()
            .filter(|task| task.bp_id == bp_id)
            .map(|task| ConfigTask {
                task_id: task.id,
                is_online: task.is_online != 0,
                activity_id: task.activity_id,
                min_type_id: TaskLoopType::from_id(task.loop_type)
                    .map(TaskLoopType::id)
                    .unwrap_or(task.loop_type),
                expiry_time: parse_time(&task.end_time),
            }),
    )
    .await
}

pub(super) async fn ensure_battle_pass_tasks_in_transaction(
    conn: &mut SqliteConnection,
    user_id: i64,
    bp_id: i32,
) -> sqlx::Result<()> {
    sqlx::query(
        "DELETE FROM user_tasks
         WHERE user_id = ? AND type_id = ? AND activity_id != ?",
    )
    .bind(user_id)
    .bind(TaskType::BattlePass.id())
    .bind(bp_id)
    .execute(&mut *conn)
    .await?;

    for task in config::configs::get()
        .bp_task
        .iter()
        .filter(|task| task.bp_id == bp_id && task.is_online != 0)
    {
        ensure_task(
            conn,
            NewTask {
                user_id,
                task_type_id: TaskType::BattlePass.id(),
                task_id: task.id,
                expiry_time: parse_time(&task.end_time),
                min_type_id: TaskLoopType::from_id(task.loop_type)
                    .map(TaskLoopType::id)
                    .unwrap_or(task.loop_type),
                activity_id: task.bp_id,
            },
        )
        .await?;
    }

    Ok(())
}

pub(super) async fn ensure_task(conn: &mut SqliteConnection, task: NewTask) -> sqlx::Result<()> {
    let now = ServerTime::now_ms();
    sqlx::query(
        "INSERT OR IGNORE INTO user_tasks
         (user_id, type_id, task_id, expiry_time, min_type_id, activity_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(task.user_id)
    .bind(task.task_type_id)
    .bind(task.task_id)
    .bind(task.expiry_time)
    .bind(task.min_type_id)
    .bind(task.activity_id)
    .bind(now)
    .bind(now)
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn ensure_config_tasks(
    conn: &mut SqliteConnection,
    user_id: i64,
    type_id: i32,
    tasks: impl IntoIterator<Item = ConfigTask>,
) -> sqlx::Result<()> {
    let tasks = tasks.into_iter().collect::<Vec<_>>();
    for task in tasks.into_iter().filter(|task| task.is_online) {
        ensure_task(
            conn,
            NewTask {
                user_id,
                task_type_id: type_id,
                task_id: task.task_id,
                expiry_time: task.expiry_time,
                min_type_id: task.min_type_id,
                activity_id: task.activity_id,
            },
        )
        .await?;
    }

    Ok(())
}
