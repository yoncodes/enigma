use super::*;
use sqlx::sqlite::SqlitePoolOptions;

#[tokio::test]
async fn turnback_task_commands_enforce_daily_selection() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let tables = config::configs::get();
    let turnback = tables
        .turnback
        .iter()
        .find(|row| !row.resource_return_condition.is_empty())
        .unwrap();
    let range = tables.turnback_return_range.iter().next().unwrap();
    let range_start = range
        .loss_days
        .split_once('|')
        .unwrap()
        .0
        .parse::<i32>()
        .unwrap();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (75, 'turnback-task-gate', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let now = common::time::ServerTime::now_sec_i32();
    sqlx::query(
        "INSERT INTO user_turnback_state
            (user_id, turnback_id, start_time, end_time, leave_time)
         VALUES (75, ?, ?, ?, ?)",
    )
    .bind(turnback.id)
    .bind(now)
    .bind(now + turnback.duration_days * 86_400)
    .bind(now - (range_start + 1) * 86_400)
    .execute(&pool)
    .await
    .unwrap();
    let turnback_manager = crate::turnback::TurnbackManager::new(75);
    turnback_manager.sync_state(&pool, tables).await.unwrap();
    let resource = turnback_manager
        .info(&pool, tables)
        .await
        .unwrap()
        .info
        .unwrap()
        .resource_return
        .unwrap();
    let fixed = resource
        .resource_return_tasks
        .iter()
        .find(|task| {
            tables
                .turnback_task
                .get(task.id)
                .is_some_and(|row| row.turnback_task_type == 1)
        })
        .unwrap()
        .id;
    let inactive = resource.left_task_ids[0];
    let mut tasks = TaskManager::new(75);

    assert!(matches!(
        tasks.finish_read(&pool, Some(inactive)).await,
        Err(AppError::InvalidRequest)
    ));
    assert!(matches!(
        tasks.finish(&pool, inactive).await,
        Err(AppError::InvalidRequest)
    ));
    sqlx::query(
        "UPDATE user_tasks SET progress = 1, has_finished = 1
         WHERE user_id = 75 AND type_id = ? AND task_id = ?",
    )
    .bind(TaskType::Turnback.id())
    .bind(inactive)
    .execute(&pool)
    .await
    .unwrap();
    assert!(matches!(
        tasks
            .finish_all(
                &pool,
                TaskType::Turnback.id(),
                None,
                Vec::new(),
                Some(turnback.id),
            )
            .await,
        Err(AppError::InvalidRequest)
    ));

    sqlx::query(
        "UPDATE user_tasks SET progress = 1, has_finished = 1
         WHERE user_id = 75 AND type_id = ? AND task_id = ?",
    )
    .bind(TaskType::Turnback.id())
    .bind(fixed)
    .execute(&pool)
    .await
    .unwrap();
    let yesterday = common::time::ServerTime::server_day(common::time::ServerTime::now_ms()) - 1;
    sqlx::query("UPDATE user_turnback_state SET return_random_refresh_day = ? WHERE user_id = 75")
        .bind(yesterday)
        .execute(&pool)
        .await
        .unwrap();
    assert!(matches!(
        tasks.finish(&pool, fixed).await,
        Err(AppError::InvalidRequest)
    ));
    let fixed = task_db::get_by_id(&pool, 75, fixed).await.unwrap().unwrap();
    assert_eq!(fixed.progress, 0);
    assert!(!fixed.has_finished);
    assert_eq!(fixed.finish_count, 0);
}

#[tokio::test]
async fn anecdote_tasks_reconcile_finished_plot_groups() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'story-tasks', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_hero_story_state (user_id, story_id, unlock)
         VALUES (1, 31, 1)",
    )
    .execute(&pool)
    .await
    .unwrap();
    task_db::ensure_tasks_for_type(&pool, 1, TaskType::NecrologistStory)
        .await
        .unwrap();
    sqlx::query(
        "UPDATE user_tasks
         SET progress = 1, has_finished = 0, finish_count = 1
         WHERE user_id = 1 AND type_id = 65 AND task_id = 650509",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_necrologist_story_plots (user_id, story_id, plot_id, state)
         VALUES (1, 31, 315401, 4),
                (1, 31, 315407, 4),
                (1, 31, 302001, 4),
                (1, 32, 302001, 4)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let reply = TaskManager::new(1)
        .get_info(&pool, Vec::new())
        .await
        .unwrap();
    let progress = reply
        .task_info
        .into_iter()
        .map(|task| (task.id, task.progress))
        .collect::<HashMap<_, _>>();

    assert_eq!(progress.get(&650501), Some(&1));
    assert_eq!(progress.get(&650508), Some(&1));
    assert_eq!(progress.get(&650509), Some(&1));
    assert_eq!(progress.get(&650601), Some(&0));
    assert_eq!(progress.get(&650608), Some(&0));
    let claimed = task_db::get_by_id(&pool, 1, 650509).await.unwrap().unwrap();
    assert_eq!(claimed.finish_count, 1);
    assert!(!claimed.has_finished);
}

#[tokio::test]
async fn weekwalk_task_info_repairs_stars_without_reopening_claimed_rewards() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'weekwalk-task-repair', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::game::weekwalk::ensure_cycle(
        &pool,
        1,
        59,
        0,
        i32::MAX,
        &database::db::game::weekwalk::WeekwalkMapSeed {
            map_id: 101,
            scene_id: 101,
            layer: 1,
            is_deep: false,
            buff_id: 0,
            encounters: vec![database::db::game::weekwalk::WeekwalkEncounterSeed {
                battle_id: 800101,
                element_id: 10112,
                visible: true,
            }],
        },
    )
    .await
    .unwrap();
    sqlx::query(
        "UPDATE user_weekwalk_battles SET star = 2, max_star = 2
         WHERE user_id = 1 AND map_id = 101 AND battle_id = 800101",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_tasks
         (user_id, type_id, task_id, progress, has_finished, finish_count)
         VALUES (1, 7, 73011, 0, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let mut tasks = TaskManager::new(1);
    let repaired = tasks
        .get_info(&pool, vec![TaskType::WeekWalk.id() as u32])
        .await
        .unwrap();
    let repaired = repaired
        .task_info
        .iter()
        .find(|task| task.id == 73011)
        .unwrap();
    assert_eq!(repaired.progress, 2);
    assert!(repaired.has_finished);

    let claimed = tasks.finish(&pool, 73011).await.unwrap();
    assert_eq!(claimed.reply.finish_count, Some(1));
    let refreshed = tasks
        .get_info(&pool, vec![TaskType::WeekWalk.id() as u32])
        .await
        .unwrap();
    let refreshed = refreshed
        .task_info
        .iter()
        .find(|task| task.id == 73011)
        .unwrap();
    assert_eq!(refreshed.progress, 2);
    assert_eq!(refreshed.finish_count, Some(1));
    assert!(!refreshed.has_finished);

    sqlx::query(
        "UPDATE user_tasks SET progress = 1, has_finished = 1
         WHERE user_id = 1 AND type_id = 7 AND task_id = 72001",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert!(tasks.finish(&pool, 72001).await.is_err());
    let inactive = task_db::get_by_id(&pool, 1, 72001).await.unwrap().unwrap();
    assert_eq!(inactive.finish_count, 0);
}

#[tokio::test]
async fn claimed_task_is_persisted_as_no_longer_claimable() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (1, 'task', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_tasks
         (user_id, type_id, task_id, progress, has_finished, finish_count)
         VALUES (1, 1, 40100, 1, 1, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let task = task_db::get_by_id(&pool, 1, 40100).await.unwrap().unwrap();
    let mut tx = pool.begin().await.unwrap();
    let claimed = task_db::finish_task_in_transaction(&mut tx, &task)
        .await
        .unwrap()
        .unwrap();
    tx.commit().await.unwrap();

    assert_eq!(claimed.finish_count, 1);
    assert!(!claimed.has_finished);
    let stored = task_db::get_by_id(&pool, 1, 40100).await.unwrap().unwrap();
    assert_eq!(stored.finish_count, 1);
    assert!(!stored.has_finished);

    task_db::sync_progress(&pool, 1, 1, 40100, 1, 1)
        .await
        .unwrap();
    let synced = task_db::get_by_id(&pool, 1, 40100).await.unwrap().unwrap();
    assert!(!synced.has_finished);
}

#[tokio::test]
async fn task_completion_claims_reached_activity_milestone() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (1, 'task', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_tasks
         (user_id, type_id, task_id, progress, has_finished, finish_count)
         VALUES (1, 2, 20052, 5, 1, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_task_activity
         (user_id, type_id, define_id, value, gain_value, expiry_time)
         VALUES (1, 2, 7, 25, 23, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let claim = TaskManager::new(1).finish(&pool, 20052).await.unwrap();
    let activity = &claim.activity_info[0];

    assert!(claim.act233_bp_scores.is_empty());
    assert_eq!(activity.define_id, 8);
    assert_eq!(activity.value, 27);
    assert_eq!(activity.gain_value, Some(27));
    assert_eq!(claim.rewards.currency_ids, vec![(10, 90)]);
    assert_eq!(claim.rewards.power_item_ids, vec![11]);
}

#[tokio::test]
async fn act233_task_claims_settle_exact_score_and_keep_read_unsupported() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'act233-claim-guard', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_act233_bp_state
         (user_id, activity_id, bp_id, score)
         VALUES (1, 13716, 1, 100)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_tasks
         (user_id, type_id, task_id, progress, has_finished, finish_count, activity_id, updated_at)
         VALUES (1, 79, 790001, 1, 1, 0, 13716, 123),
                (1, 79, 790002, 2, 1, 0, 13716, 123),
                (1, 79, 790003, 0, 0, 0, 13716, 123),
                (1, 79, 790009, 10, 1, 0, 13716, 123)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let mut tasks = TaskManager::new(1);
    let first = tasks.finish(&pool, 790001).await.unwrap();
    assert_eq!(first.reply.finish_count, Some(1));
    assert_eq!(
        first.act233_bp_scores,
        vec![database::db::game::act233_bp::Act233BpScoreUpdate {
            activity_id: 13716,
            bp_id: 1,
            score: 200,
        }]
    );
    assert_eq!(
        database::db::game::act233_bp::get_state(&pool, 1, 13716, 1)
            .await
            .unwrap()
            .score,
        200
    );

    let all = tasks
        .finish_all(&pool, TaskType::ActBp.id(), None, vec![790009], Some(13716))
        .await
        .unwrap();
    assert_eq!(all.task_info[0].finish_count, Some(1));
    assert_eq!(all.act233_bp_scores[0].score, 400);
    assert_eq!(
        database::db::game::act233_bp::get_state(&pool, 1, 13716, 1)
            .await
            .unwrap()
            .score,
        400
    );

    assert!(matches!(
        tasks.finish(&pool, 790009).await,
        Err(AppError::InvalidRequest)
    ));
    assert_eq!(
        database::db::game::act233_bp::get_state(&pool, 1, 13716, 1)
            .await
            .unwrap()
            .score,
        400
    );
    assert!(matches!(
        tasks.finish_read(&pool, Some(790003)).await,
        Err(AppError::InvalidRequest)
    ));

    let stored = task_db::get_by_id(&pool, 1, 790001).await.unwrap().unwrap();
    assert!(!stored.has_finished);
    assert_eq!(stored.finish_count, 1);
    let untouched = task_db::get_by_id(&pool, 1, 790002).await.unwrap().unwrap();
    assert!(untouched.has_finished);
    assert_eq!(untouched.finish_count, 0);
    let second = task_db::get_by_id(&pool, 1, 790009).await.unwrap().unwrap();
    assert!(!second.has_finished);
    assert_eq!(second.finish_count, 1);
    let unread = task_db::get_by_id(&pool, 1, 790003).await.unwrap().unwrap();
    assert_eq!(unread.progress, 0);
    assert!(!unread.has_finished);
    assert_eq!(unread.finish_count, 0);
    assert_eq!(unread.updated_at, 123);
}

#[tokio::test]
async fn copost_catch_and_sonnet_tasks_progress_and_resolve_rewards() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'copost-sonnet-tasks', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    task_db::ensure_tasks_for_type(&pool, 1, TaskType::CopostCatch)
        .await
        .unwrap();
    task_db::ensure_tasks_for_type(&pool, 1, TaskType::Sonnet)
        .await
        .unwrap();

    let updated = task_db::sync_event_tasks(
        &pool,
        1,
        task_db::TaskEvent::CurrencyDec {
            currency_id: 4,
            amount: 800,
        },
    )
    .await
    .unwrap();
    assert!(
        updated
            .iter()
            .any(|task| task.task_id == 620005 && task.has_finished)
    );

    let ep_updated = task_db::sync_event_tasks(
        &pool,
        1,
        task_db::TaskEvent::EpisodeFinish { episode_id: 31301 },
    )
    .await
    .unwrap();
    assert!(
        ep_updated
            .iter()
            .any(|task| task.task_id == 810001 && task.has_finished)
    );

    let meta_updated =
        task_db::sync_event_tasks(&pool, 1, task_db::TaskEvent::TaskFinish { task_id: 810001 })
            .await
            .unwrap();
    assert!(
        meta_updated
            .iter()
            .any(|task| task.task_id == 810007 && task.progress == 1)
    );

    assert!(
        !super::rewards::task_rewards(TaskType::CopostCatch.id(), 620005)
            .material_changes()
            .is_empty()
    );
    assert!(
        !super::rewards::task_rewards(TaskType::Sonnet.id(), 810001)
            .material_changes()
            .is_empty()
    );
}

#[tokio::test]
async fn task_types_12_21_40_63_72_seed_reconcile_and_resolve_rewards() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'extra-task-types', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO heroes (uid, user_id, hero_id, create_time, level, exp, rank, breakthrough, skin, faith, active_skill_level, ex_skill_level)
         VALUES (100, 1, 3123, 0, 1, 0, 1, 0, 312301, 0, 1, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let mut manager = TaskManager::new(1);
    manager.sync_login(&pool, false).await.unwrap();
    let reply = manager
        .get_info(&pool, vec![12, 21, 40, 63, 72])
        .await
        .unwrap();

    let act109: Vec<_> = reply
        .task_info
        .iter()
        .filter(|task| task.r#type == Some(12))
        .collect();
    let explore: Vec<_> = reply
        .task_info
        .iter()
        .filter(|task| task.r#type == Some(21))
        .collect();
    let tower: Vec<_> = reply
        .task_info
        .iter()
        .filter(|task| task.r#type == Some(40))
        .collect();
    let link_pkg: Vec<_> = reply
        .task_info
        .iter()
        .filter(|task| task.r#type == Some(63))
        .collect();
    let compose: Vec<_> = reply
        .task_info
        .iter()
        .filter(|task| task.r#type == Some(72))
        .collect();

    assert_eq!(act109.len(), 28);
    assert_eq!(explore.len(), 57);
    assert!(!tower.is_empty());
    assert_eq!(link_pkg.len(), 14);
    assert!(
        link_pkg
            .iter()
            .any(|task| task.id == 83056301 && task.has_finished)
    );
    assert!(compose.len() >= 32);

    assert!(
        !super::rewards::task_rewards(TaskType::Activity109.id(), 120001)
            .material_changes()
            .is_empty()
    );
    assert!(
        !super::rewards::task_rewards(TaskType::Explore.id(), 210101)
            .material_changes()
            .is_empty()
    );
    assert!(
        !super::rewards::task_rewards(TaskType::StoreLinkPackage.id(), 83056301)
            .material_changes()
            .is_empty()
    );
    assert!(
        !super::rewards::task_rewards(TaskType::TowerCompose.id(), 93001007)
            .material_changes()
            .is_empty()
    );
}
