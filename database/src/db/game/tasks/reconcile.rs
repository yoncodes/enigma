use crate::models::game::tasks::UserTask;
use sqlx::{Sqlite, SqlitePool, Transaction};
use std::collections::{BTreeMap, BTreeSet};

use super::super::necrologist_story;
use super::{
    TaskType, add_progress_in_transaction, ensure_min_progress_in_transaction,
    ensure_tasks_for_type, ensure_tasks_for_type_in_transaction, event, sync_progress,
};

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

fn parse_story_question_progress(raw: Option<&str>) -> (bool, i32) {
    raw.and_then(|raw| serde_json::from_str::<serde_json::Value>(raw).ok())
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
                        .collect::<BTreeSet<_>>()
                        .len() as i32
                })
                .unwrap_or(0);
            (has_result, questions)
        })
        .unwrap_or((false, 0))
}

pub(super) async fn reconcile_necrologist_story_tasks_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> sqlx::Result<Vec<UserTask>> {
    ensure_tasks_for_type_in_transaction(tx, user_id, TaskType::NecrologistStory).await?;
    let finished = necrologist_story::finished_plots(tx, user_id).await?;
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

    // Reconcile HeroStoryCommonTask cumulative chapter progress from saved necrologist story
    // plots and interactive question/result state without hardcoding any story or plot IDs.
    let mut common_tasks_by_story: BTreeMap<i32, Vec<&config::hero_story_task::HeroStoryTask>> =
        BTreeMap::new();
    for task in configs.hero_story_task.iter().filter(|task| {
        task.is_online != 0
            && task.listener_type == "HeroStoryCommonTask"
            && task.listener_param.starts_with("0#")
    }) {
        common_tasks_by_story
            .entry(task.story_id)
            .or_default()
            .push(task);
    }

    for (story_id, tasks) in common_tasks_by_story {
        let info = necrologist_story::story_info(&mut *tx, user_id, story_id).await?;
        let (has_result, answered_questions) = parse_story_question_progress(info.as_deref());
        let has_end_plot = configs.hero_story_plot_group.iter().any(|plot| {
            plot.story_id == story_id
                && plot.is_end == "1"
                && finished.contains(&(story_id, plot.id))
        });
        if !has_result && answered_questions == 0 && !has_end_plot {
            continue;
        }
        let finished_plots = finished.iter().filter(|(sid, _)| *sid == story_id).count() as i32;
        let max_chapter_target = tasks
            .iter()
            .map(|task| task.max_progress)
            .max()
            .unwrap_or(0);
        let completed = if has_result || has_end_plot {
            max_chapter_target
        } else {
            (finished_plots + answered_questions).min(max_chapter_target)
        };
        if completed <= 0 {
            continue;
        }
        for task in tasks {
            if let Some(task) = ensure_min_progress_in_transaction(
                tx,
                user_id,
                TaskType::NecrologistStory.id(),
                task.id,
                completed,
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
