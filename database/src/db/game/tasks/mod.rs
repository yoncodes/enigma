use crate::models::game::tasks::UserTask;
use common::time::ServerTime;
use sqlx::{Sqlite, SqliteConnection, SqlitePool, Transaction};

use super::battle_pass;

pub mod act128;
mod act229;
mod activity;
mod event;
mod weekwalk;
mod weekwalk_v2;

pub use act229::sync_act229_tasks;

pub use activity::{
    add_activity, add_activity_in_transaction, claim_activity_bonus,
    claim_activity_bonus_in_transaction, list_activity,
};
pub use event::{
    ProductionLineAction, TaskEvent, sync_event_tasks, sync_event_tasks_in_transaction,
    sync_hero_invitation_claims_in_transaction,
};
pub use weekwalk::sync_weekwalk_tasks;
pub(crate) use weekwalk::sync_weekwalk_tasks_in_transaction;
pub use weekwalk_v2::sync_weekwalk_v2_tasks;
pub(crate) use weekwalk_v2::{
    reset_weekwalk_v2_tasks_in_transaction, sync_weekwalk_v2_tasks_in_transaction,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskType {
    Daily,
    Weekly,
    Achievement,
    Novice,
    Room,
    WeekWalk,
    WeekWalkVer2,
    Activity106,
    Activity109,
    Season,
    ActivityDungeon,
    BattlePass,
    Activity119,
    ActivityShow,
    Explore,
    Tower,
    Activity125,
    Activity128,
    Activity180,
    Activity189,
    Activity194,
    AssassinOutside,
    Odyssey,
    VersionActivity,
    StoreLinkPackage,
    Activity210,
    BpOperAct,
    ActBp,
    Activity220,
    TowerCompose,
    Activity229,
    MiniParty,
    ObserverBox,
    Turnback,
    CopostCatch,
    NecrologistStory,
    Sonnet,
}

impl TaskType {
    pub const fn id(self) -> i32 {
        match self {
            Self::Daily => 1,
            Self::Weekly => 2,
            Self::Achievement => 3,
            Self::Novice => 4,
            Self::Room => 6,
            Self::WeekWalk => 7,
            Self::WeekWalkVer2 => 54,
            Self::Activity106 => 8,
            Self::Activity109 => 12,
            Self::Season => 9,
            Self::ActivityDungeon => 11,
            Self::BattlePass => 10,
            Self::Activity119 => 14,
            Self::ActivityShow => 16,
            Self::Explore => 21,
            Self::Tower => 40,
            Self::Activity125 => 45,
            Self::Activity128 => 22,
            Self::Activity180 => 44,
            Self::Activity189 => 53,
            Self::Activity194 => 58,
            Self::AssassinOutside => 59,
            Self::Odyssey => 60,
            Self::VersionActivity => 62,
            Self::StoreLinkPackage => 63,
            Self::Activity210 => 67,
            Self::BpOperAct => 70,
            Self::ActBp => 79,
            Self::Activity220 => 71,
            Self::TowerCompose => 72,
            Self::Activity229 => 76,
            Self::MiniParty => 73,
            Self::ObserverBox => 74,
            Self::Turnback => 18,
            Self::CopostCatch => 64,
            Self::NecrologistStory => 65,
            Self::Sonnet => 81,
        }
    }

    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::Daily),
            2 => Some(Self::Weekly),
            3 => Some(Self::Achievement),
            4 => Some(Self::Novice),
            6 => Some(Self::Room),
            7 => Some(Self::WeekWalk),
            8 => Some(Self::Activity106),
            9 => Some(Self::Season),
            10 => Some(Self::BattlePass),
            11 => Some(Self::ActivityDungeon),
            12 => Some(Self::Activity109),
            14 => Some(Self::Activity119),
            16 => Some(Self::ActivityShow),
            18 => Some(Self::Turnback),
            21 => Some(Self::Explore),
            22 => Some(Self::Activity128),
            40 => Some(Self::Tower),
            44 => Some(Self::Activity180),
            45 => Some(Self::Activity125),
            53 => Some(Self::Activity189),
            54 => Some(Self::WeekWalkVer2),
            58 => Some(Self::Activity194),
            59 => Some(Self::AssassinOutside),
            60 => Some(Self::Odyssey),
            62 => Some(Self::VersionActivity),
            63 => Some(Self::StoreLinkPackage),
            64 => Some(Self::CopostCatch),
            65 => Some(Self::NecrologistStory),
            67 => Some(Self::Activity210),
            70 => Some(Self::BpOperAct),
            79 => Some(Self::ActBp),
            71 => Some(Self::Activity220),
            72 => Some(Self::TowerCompose),
            73 => Some(Self::MiniParty),
            74 => Some(Self::ObserverBox),
            76 => Some(Self::Activity229),
            81 => Some(Self::Sonnet),
            _ => None,
        }
    }

    pub const fn all() -> &'static [Self] {
        &[
            Self::Daily,
            Self::Weekly,
            Self::Achievement,
            Self::Novice,
            Self::Room,
            Self::WeekWalk,
            Self::WeekWalkVer2,
            Self::Activity106,
            Self::Activity109,
            Self::Season,
            Self::ActivityDungeon,
            Self::BattlePass,
            Self::Activity119,
            Self::ActivityShow,
            Self::Explore,
            Self::Tower,
            Self::Activity125,
            Self::Activity128,
            Self::Activity180,
            Self::Activity189,
            Self::Activity194,
            Self::AssassinOutside,
            Self::Odyssey,
            Self::VersionActivity,
            Self::StoreLinkPackage,
            Self::Activity210,
            Self::BpOperAct,
            Self::ActBp,
            Self::Activity220,
            Self::TowerCompose,
            Self::Activity229,
            Self::MiniParty,
            Self::ObserverBox,
            Self::CopostCatch,
            Self::NecrologistStory,
            Self::Sonnet,
        ]
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TaskLoopType {
    Daily,
    Weekly,
    Permanent,
    HalfMonth,
    Appoint,
}

impl TaskLoopType {
    pub const fn id(self) -> i32 {
        match self {
            Self::Daily => 1,
            Self::Weekly => 2,
            Self::Permanent => 3,
            Self::HalfMonth => 4,
            Self::Appoint => 5,
        }
    }

    pub const fn from_id(id: i32) -> Option<Self> {
        match id {
            1 => Some(Self::Daily),
            2 => Some(Self::Weekly),
            3 => Some(Self::Permanent),
            4 => Some(Self::HalfMonth),
            5 => Some(Self::Appoint),
            _ => None,
        }
    }
}

pub async fn ensure_tasks_for_type(
    pool: &SqlitePool,
    user_id: i64,
    task_type: TaskType,
) -> sqlx::Result<()> {
    let mut tx = pool.begin().await?;
    ensure_tasks_for_type_in_transaction(&mut tx, user_id, task_type).await?;
    tx.commit().await
}

pub async fn reconcile_necrologist_story_tasks(
    pool: &SqlitePool,
    user_id: i64,
) -> sqlx::Result<Vec<UserTask>> {
    let mut tx = pool.begin().await?;
    let updated = reconcile_necrologist_story_tasks_in_transaction(&mut tx, user_id).await?;
    tx.commit().await?;
    Ok(updated)
}

pub async fn reconcile_store_link_package_tasks(
    pool: &SqlitePool,
    user_id: i64,
) -> sqlx::Result<Vec<UserTask>> {
    ensure_tasks_for_type(pool, user_id, TaskType::StoreLinkPackage).await?;
    let owned_heroes: Vec<i32> = sqlx::query_scalar("SELECT hero_id FROM heroes WHERE user_id = ?")
        .bind(user_id)
        .fetch_all(pool)
        .await?;
    let total_login_days: i32 = sqlx::query_scalar(
        "SELECT COALESCE(addup_sign_in_day, 0) FROM user_sign_in_info WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .unwrap_or(0);

    let tables = config::configs::get();
    let mut updated = Vec::new();
    for task in tables.store_charge_conditional.iter() {
        let progress = match task.listener_type.as_str() {
            "HasHero" => {
                let target_hero = task.listener_param.trim().parse::<i32>().ok();
                if target_hero.is_some_and(|hero_id| owned_heroes.contains(&hero_id)) {
                    task.max_progress.max(1)
                } else {
                    0
                }
            }
            "TotalLoginDays" => total_login_days.max(0),
            _ => continue,
        };
        if progress > 0
            && let Some(row) = sync_progress(
                pool,
                user_id,
                TaskType::StoreLinkPackage.id(),
                task.goods_id,
                progress,
                task.max_progress,
            )
            .await?
        {
            updated.push(row);
        }
    }
    Ok(updated)
}

async fn reconcile_necrologist_story_tasks_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> sqlx::Result<Vec<UserTask>> {
    ensure_tasks_for_type_in_transaction(tx, user_id, TaskType::NecrologistStory).await?;
    let finished = super::necrologist_story::finished_plots(tx, user_id).await?;
    let configs = config::configs::get();
    let mut updated = Vec::new();

    for task in configs.hero_story_task.iter().filter(|task| {
        task.is_online != 0
            && task.listener_type == "HeroStoryPlotFinish"
            && configs.hero_story.get(task.story_id).is_some_and(|story| {
                finished.iter().any(|(story_id, plot_id)| {
                    *story_id == task.story_id
                        && event::matches_activity_pair_param(
                            &task.listener_param,
                            story.activity_id,
                            *plot_id,
                        )
                })
            })
    }) {
        if let Some(task) = add_progress_in_transaction(
            tx,
            user_id,
            TaskType::NecrologistStory.id(),
            task.id,
            task.max_progress,
            task.max_progress,
        )
        .await?
        {
            updated.push(task);
        }
    }

    // Reconcile V4.0 Auguries of Innocence (story_id=34, task param 3401) cumulative chapter count
    // from saved necrologist story plots + answered questions/result so players who completed
    // chapters before HeroStoryCommonTaskCmd was handled do not get stuck below 10/10.
    const V4A0_STORY_ID: i32 = 34;
    const V4A0_FINAL_PLOT_ID: i32 = 313410;
    const V4A0_COMMON_TASK_PARAM: i32 = 3401;
    const V4A0_TOTAL_CHAPTERS: i32 = 10;
    let v4a0_finished_plots = finished
        .iter()
        .filter(|(story_id, _)| *story_id == V4A0_STORY_ID)
        .count() as i32;
    let v4a0_info = super::necrologist_story::story_info(&mut *tx, user_id, V4A0_STORY_ID).await?;
    let (has_result, answered_questions) = v4a0_info
        .as_deref()
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
        .map(|val| {
            let has_result = val
                .get("lastShowResult")
                .and_then(serde_json::Value::as_i64)
                .is_some_and(|result| result != 0);
            let questions = val
                .get("questionList")
                .and_then(serde_json::Value::as_array)
                .map(|list| {
                    list.iter()
                        .filter_map(|item| item.get("id").and_then(serde_json::Value::as_i64))
                        .collect::<std::collections::BTreeSet<_>>()
                        .len() as i32
                })
                .unwrap_or(0);
            (has_result, questions)
        })
        .unwrap_or((false, 0));
    let v4a0_completed = if has_result || finished.contains(&(V4A0_STORY_ID, V4A0_FINAL_PLOT_ID)) {
        V4A0_TOTAL_CHAPTERS
    } else {
        (v4a0_finished_plots + answered_questions).min(V4A0_TOTAL_CHAPTERS)
    };
    if v4a0_completed > 0 {
        for task in configs.hero_story_task.iter().filter(|task| {
            task.is_online != 0
                && task.story_id == V4A0_STORY_ID
                && task.listener_type == "HeroStoryCommonTask"
                && event::matches_hero_story_common_task_param(
                    &task.listener_param,
                    V4A0_COMMON_TASK_PARAM,
                )
        }) {
            if let Some(task) = ensure_min_progress_in_transaction(
                tx,
                user_id,
                TaskType::NecrologistStory.id(),
                task.id,
                v4a0_completed,
                task.max_progress,
            )
            .await?
            {
                updated.push(task);
            }
        }
    }

    Ok(updated)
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

async fn ensure_bp_oper_act_tasks_in_transaction(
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

async fn ensure_battle_pass_tasks_in_transaction(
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

async fn set_type_expiry(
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

async fn set_task_loop_expiry(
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

async fn set_activity_expiry(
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

async fn ensure_task(conn: &mut SqliteConnection, task: NewTask) -> sqlx::Result<()> {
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

async fn ensure_min_progress_in_transaction(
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

async fn get_by_type_and_id(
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

fn max_finish_count(type_id: i32, task_id: i32) -> i32 {
    let tables = config::configs::get();
    match TaskType::from_id(type_id) {
        Some(TaskType::Daily) => tables
            .task_daily
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Weekly) => tables
            .task_weekly
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Achievement) => tables
            .task_achievement
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Novice) => tables
            .task_guide
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Room) => tables
            .task_room
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::WeekWalk) => tables
            .task_weekwalk
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::WeekWalkVer2) => tables
            .task_weekwalk_ver2
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Season) => tables
            .task_season
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::BattlePass) => 1,
        Some(TaskType::Activity106) => tables
            .activity106_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::ActivityDungeon) => tables
            .activity113_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Activity119) => 1,
        Some(TaskType::ActivityShow) => tables
            .task_activity_show
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Activity125) => 1,
        Some(TaskType::Activity128) => tables
            .activity128_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Activity180) => 1,
        Some(TaskType::Activity189) => 1,
        Some(TaskType::Activity194) => 1,
        Some(TaskType::AssassinOutside) => tables
            .assassin_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::Odyssey) => 1,
        Some(TaskType::VersionActivity) => 1,
        Some(TaskType::Activity210) => 1,
        Some(TaskType::BpOperAct) => 1,
        Some(TaskType::ActBp) => 1,
        Some(TaskType::Activity220) => 1,
        Some(TaskType::Activity229) => tables
            .activity229_task
            .get(task_id)
            .map(|task| task.max_finish_count)
            .unwrap_or(1),
        Some(TaskType::MiniParty) => 1,
        Some(TaskType::ObserverBox) => 1,
        Some(TaskType::Turnback) => 1,
        Some(TaskType::CopostCatch) => tables
            .copost_catch_task
            .get(task_id)
            .map(|task| task.finish_num.max(1))
            .unwrap_or(1),
        Some(TaskType::NecrologistStory) => 1,
        Some(TaskType::Sonnet) => 1,
        Some(TaskType::Activity109)
        | Some(TaskType::Explore)
        | Some(TaskType::Tower)
        | Some(TaskType::StoreLinkPackage)
        | Some(TaskType::TowerCompose) => 1,
        None => 1,
    }
}

fn parse_time(value: &str) -> i32 {
    ServerTime::config_datetime_sec(value).unwrap_or(0)
}

struct NewTask {
    user_id: i64,
    task_type_id: i32,
    task_id: i32,
    expiry_time: i32,
    min_type_id: i32,
    activity_id: i32,
}

impl NewTask {
    const fn new(
        user_id: i64,
        task_type_id: i32,
        task_id: i32,
        activity_id: i32,
        min_type_id: i32,
    ) -> Self {
        Self {
            user_id,
            task_type_id,
            task_id,
            expiry_time: 0,
            min_type_id,
            activity_id,
        }
    }
}

struct ConfigTask {
    task_id: i32,
    is_online: bool,
    activity_id: i32,
    min_type_id: i32,
    expiry_time: i32,
}

impl ConfigTask {
    const fn online(task_id: i32, is_online: i32, activity_id: i32) -> Self {
        Self {
            task_id,
            is_online: is_online != 0,
            activity_id,
            min_type_id: 0,
            expiry_time: 0,
        }
    }

    fn looped(task_id: i32, is_online: i32, activity_id: i32, loop_type: i32) -> Self {
        Self {
            task_id,
            is_online: is_online != 0,
            activity_id,
            min_type_id: TaskLoopType::from_id(loop_type)
                .map(TaskLoopType::id)
                .unwrap_or(loop_type),
            expiry_time: 0,
        }
    }

    fn act_bp(
        task_id: i32,
        is_online: i32,
        activity_id: i32,
        loop_type: i32,
        weekly_expiry: i32,
    ) -> Self {
        let min_type_id = TaskLoopType::from_id(loop_type)
            .map(TaskLoopType::id)
            .unwrap_or(loop_type);
        Self {
            task_id,
            is_online: is_online != 0,
            activity_id,
            min_type_id,
            expiry_time: if min_type_id == TaskLoopType::Weekly.id() {
                weekly_expiry
            } else {
                0
            },
        }
    }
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

pub fn current_battle_pass_id() -> Option<i32> {
    current_battle_pass_id_at(ServerTime::now_sec_i32())
}

fn current_battle_pass_id_at(now_sec: i32) -> Option<i32> {
    let tables = config::configs::get();
    pick_current_battle_pass_id(tables.bp.iter().map(|bp| {
        (
            bp.bp_id,
            bp.activity_id,
            tables.battle_pass_bonuses(bp.bp_id).next().is_some(),
            tables
                .battle_pass_tasks(bp.bp_id)
                .filter(|task| task.is_online != 0)
                .any(|task| {
                    let Some(start) = ServerTime::config_datetime_sec(&task.start_time) else {
                        return false;
                    };
                    let Some(end) = ServerTime::config_datetime_sec(&task.end_time) else {
                        return false;
                    };
                    start <= now_sec && now_sec <= end
                }),
        )
    }))
}

fn pick_current_battle_pass_id(
    candidates: impl IntoIterator<Item = (i32, i32, bool, bool)>,
) -> Option<i32> {
    candidates
        .into_iter()
        .filter(|(_, _, has_bonus, is_active)| *has_bonus && *is_active)
        .max_by_key(|(bp_id, activity_id, _, _)| (*activity_id > 0, *activity_id, *bp_id))
        .map(|(bp_id, _, _, _)| bp_id)
}

pub fn current_battle_pass() -> Option<&'static config::bp::Bp> {
    let bp_id = current_battle_pass_id()?;
    config::configs::get().battle_pass(bp_id)
}

#[cfg(test)]
mod tests;
