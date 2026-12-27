use super::*;
use crate::db::game::{activity_state::ActivityStateKind, player_card};
use sqlx::sqlite::SqlitePoolOptions;
use std::collections::HashMap;

async fn setup_db(user_id: i64) -> SqlitePool {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, level, created_at, updated_at)
         VALUES (?, 'ach-test', 50, 0, 0)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO player_info (player_id, total_login_days, tower_layer_metre, created_at, updated_at)
         VALUES (?, 30, 500, 0, 0)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();
    pool
}

#[tokio::test]
async fn reconcile_snapshot_evaluates_progression_listeners_and_meta_chains() {
    let user_id = 401;
    let pool = setup_db(user_id).await;
    let tables = config::configs::get();

    sqlx::query(
        "INSERT INTO heroes
         (uid, user_id, hero_id, create_time, level, exp, rank, breakthrough, skin, faith, active_skill_level, ex_skill_level, talent)
         VALUES (1, ?, 3023, 0, 121, 0, 4, 0, 0, 24999, 1, 0, 10)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO equipment (uid, user_id, equip_id, level, exp, break_lv, count, is_lock, refine_lv, created_at, updated_at)
         VALUES (1, ?, 1001, 60, 0, 3, 1, 0, 1, 0, 0)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    let ep_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "EpisodeFinish" && t.listener_param.parse::<i32>().is_ok())
        .unwrap();
    let ep_id: i32 = ep_task.listener_param.parse().unwrap();
    let ep_chapter = tables.episode.get(ep_id).map_or(101, |e| e.chapter_id);
    sqlx::query(
        "INSERT INTO user_dungeons
         (user_id, chapter_id, episode_id, star, challenge_count, has_record,
          left_return_all_num, today_pass_num, today_total_num, created_at, updated_at)
         VALUES (?, ?, ?, 2, 1, 0, 0, 0, 0, 0, 0)",
    )
    .bind(user_id)
    .bind(ep_chapter)
    .bind(ep_id)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO user_weekwalk_v2_cups (user_id, layer_id, battle_id, cup_id, result)
         VALUES (?, 1, 1, 1, 4)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    let gallery_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "Act128BossTypeHighestPoint")
        .unwrap();
    let boss_type: i32 = gallery_task.listener_param.parse().unwrap();
    sqlx::query(
        "INSERT INTO user_activity_state (user_id, activity_id, kind, entry_id, progress, state, updated_at)
         VALUES (?, 0, ?, ?, ?, 0, 0)",
    )
    .bind(user_id)
    .bind(ActivityStateKind::Act128Gallery.id())
    .bind(boss_type)
    .bind(gallery_task.max_progress)
    .execute(&pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO user_manufacture_state (user_id, trade_level, updated_at)
         VALUES (?, 10, 0)",
    )
    .bind(user_id)
    .execute(&pool)
    .await
    .unwrap();

    let meta_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "AchievementTaskFinish" && !t.listener_param.is_empty())
        .unwrap();
    for prereq in meta_task
        .listener_param
        .split('#')
        .filter_map(|p| p.parse::<i32>().ok())
    {
        sqlx::query(
            "INSERT OR REPLACE INTO user_achievements
             (user_id, achievement_id, progress, has_finish, is_new, finish_time, created_at, updated_at)
             VALUES (?, ?, 1, 1, 0, 1, 1, 1)",
        )
        .bind(user_id)
        .bind(prereq)
        .execute(&pool)
        .await
        .unwrap();
    }

    reconcile_snapshot(&pool, user_id).await.unwrap();
    let rows = get_achievements(&pool, user_id).await.unwrap();
    assert_eq!(rows.len(), tables.achievement_task.iter().count());
    let by_id: HashMap<i32, Achievement> = rows
        .into_iter()
        .map(|row| (row.achievement_id, row))
        .collect();

    assert!(by_id[&ep_task.id].has_finish);
    assert!(by_id[&gallery_task.id].has_finish);
    assert!(by_id[&meta_task.id].has_finish);

    let hero_lv_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "HeroReachLevelCount")
        .unwrap();
    assert!(by_id[&hero_lv_task.id].progress >= 1);

    let talent_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "HeroTalentCount")
        .unwrap();
    assert!(by_id[&talent_task.id].progress >= 1);

    let faith_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "HeroReachFaithCount")
        .unwrap();
    assert!(by_id[&faith_task.id].progress >= 1);

    let equip_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "EquipLvReachCount")
        .unwrap();
    assert!(by_id[&equip_task.id].progress >= 1);

    let cup_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "WeekwalkVer2SeasonCup" && t.listener_param == "3#3")
        .unwrap();
    assert!(by_id[&cup_task.id].progress >= 1);

    let trade_task = tables
        .achievement_task
        .iter()
        .find(|t| t.listener_type == "TradeLevel")
        .unwrap();
    assert!(by_id[&trade_task.id].progress >= 1);
}

#[tokio::test]
async fn player_card_achievement_count_excludes_hidden_and_deduplicates_tiers() {
    let user_id = 402;
    let pool = setup_db(user_id).await;
    let tables = config::configs::get();

    let mut tasks_by_achievement: HashMap<i32, Vec<i32>> = HashMap::new();
    for task in tables.achievement_task.iter() {
        tasks_by_achievement
            .entry(task.achievement_id)
            .or_default()
            .push(task.id);
    }
    let multi_tier_tasks = tasks_by_achievement
        .iter()
        .find(|(ach_id, task_ids)| {
            task_ids.len() >= 2
                && tables
                    .achievement
                    .get(**ach_id)
                    .is_some_and(|a| a.category != HIDDEN_ACHIEVEMENT_CATEGORY)
        })
        .unwrap()
        .1
        .clone();
    let hidden_task = tables
        .achievement_task
        .iter()
        .find(|t| is_hidden_achievement_task(t.id))
        .unwrap()
        .id;

    for task_id in [multi_tier_tasks[0], multi_tier_tasks[1], hidden_task] {
        sqlx::query(
            "INSERT INTO user_achievements
             (user_id, achievement_id, progress, has_finish, is_new, finish_time, created_at, updated_at)
             VALUES (?, ?, 1, 1, 1, 10, 10, 10)",
        )
        .bind(user_id)
        .bind(task_id)
        .execute(&pool)
        .await
        .unwrap();
    }

    assert_eq!(
        count_finished_achievements(&pool, user_id).await.unwrap(),
        1
    );
    let card = player_card::get_player_card_info(&pool, user_id)
        .await
        .unwrap();
    assert_eq!(card.achievement_count, 1);

    let first_clear = clear_new_flags(&pool, user_id, vec![multi_tier_tasks[0]])
        .await
        .unwrap();
    assert_eq!(first_clear.len(), 1);
    assert!(!first_clear[0].is_new);

    let second_clear = clear_new_flags(&pool, user_id, vec![multi_tier_tasks[0]])
        .await
        .unwrap();
    assert!(second_clear.is_empty());
}
