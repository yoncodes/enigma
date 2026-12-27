use crate::{
    db::game::{battle, tasks},
    models::game::tasks::UserTask,
};
use anyhow::Result;
use sqlx::SqlitePool;

use super::settlement::PreviousSettlement;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WeekwalkV2BattleSelection {
    pub layer_id: i32,
    pub element_id: i32,
    pub battle_id: i32,
    pub battle_index: i32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeekwalkV2HeroBattleStat {
    pub hero_id: i32,
    pub harm: i64,
    pub single_high_harm: i64,
    pub hurt: i64,
    pub heal: i64,
    pub healed: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekwalkV2BattleCompletion<'a> {
    pub layer_id: i32,
    pub element_id: i32,
    pub battle_id: i32,
    pub fight_id: i64,
    pub hero_ids: &'a [i32],
    pub skill_ids: &'a [i32],
    pub cups: &'a [(i32, i32)],
    pub hero_stats: &'a [WeekwalkV2HeroBattleStat],
    pub reveal_element_id: Option<i32>,
    pub next_layer_id: Option<i32>,
}

#[derive(Clone, Debug)]
pub struct WeekwalkV2CompletionResult {
    pub task_updates: Vec<UserTask>,
    pub season_all_pass: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekwalkV2BattleSeed {
    pub battle_id: i32,
    pub element_id: i32,
    pub index: i32,
    pub visible: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekwalkV2LayerSeed {
    pub layer_id: i32,
    pub scene_id: i32,
    pub unlock: bool,
    pub battles: Vec<WeekwalkV2BattleSeed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WeekwalkV2Seed {
    pub time_id: i32,
    pub start_time: i64,
    pub end_time: i64,
    pub pop_rule: bool,
    pub layers: Vec<WeekwalkV2LayerSeed>,
    pub previous_time_id: Option<i32>,
    pub previous_layer_ids: Vec<i32>,
}

pub async fn ensure_weekwalk_v2_state(
    pool: &SqlitePool,
    user_id: i64,
    seed: &WeekwalkV2Seed,
) -> Result<bool> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let current: Option<i32> =
        sqlx::query_scalar("SELECT time_id FROM user_weekwalk_v2_info WHERE user_id = ?")
            .bind(user_id)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(current) = current.filter(|current| *current >= seed.time_id) {
        tx.commit().await?;
        return Ok(current == seed.time_id);
    }

    let settlement = PreviousSettlement::load(&mut tx, user_id, seed, current).await?;
    for table in [
        "user_weekwalk_v2_battle_hero_stats",
        "user_weekwalk_v2_snapshot_skills",
        "user_weekwalk_v2_snapshots",
        "user_weekwalk_v2_prev_settle_layers",
        "user_weekwalk_v2_prev_settle",
        "user_weekwalk_v2_elements",
        "user_weekwalk_v2_cups",
        "user_weekwalk_v2_battle_skills",
        "user_weekwalk_v2_battle_heroes",
        "user_weekwalk_v2_battles",
        "user_weekwalk_v2_layers",
        "user_weekwalk_v2_info",
    ] {
        sqlx::query(&format!("DELETE FROM {table} WHERE user_id = ?"))
            .bind(user_id)
            .execute(&mut *tx)
            .await?;
    }

    sqlx::query(
        "INSERT INTO user_weekwalk_v2_info
         (user_id, time_id, start_time, end_time, pop_rule) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(user_id)
    .bind(seed.time_id)
    .bind(seed.start_time)
    .bind(seed.end_time)
    .bind(seed.pop_rule)
    .execute(&mut *tx)
    .await?;

    for layer in &seed.layers {
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_layers
             (user_id, layer_id, scene_id, all_pass, finished, unlock, show_finished, params)
             VALUES (?, ?, ?, 0, 0, ?, 0, '')",
        )
        .bind(user_id)
        .bind(layer.layer_id)
        .bind(layer.scene_id)
        .bind(layer.unlock)
        .execute(&mut *tx)
        .await?;

        for battle in &layer.battles {
            sqlx::query(
                "INSERT INTO user_weekwalk_v2_battles
                 (user_id, layer_id, battle_id, status, hero_group_select, element_id, params)
                 VALUES (?, ?, ?, 0, 0, ?, '')",
            )
            .bind(user_id)
            .bind(layer.layer_id)
            .bind(battle.battle_id)
            .bind(battle.element_id)
            .execute(&mut *tx)
            .await?;
            sqlx::query(
                "INSERT INTO user_weekwalk_v2_elements
                 (user_id, layer_id, element_id, finish, index_num, visible)
                 VALUES (?, ?, ?, 0, ?, ?)",
            )
            .bind(user_id)
            .bind(layer.layer_id)
            .bind(battle.element_id)
            .bind(battle.index)
            .bind(battle.visible)
            .execute(&mut *tx)
            .await?;
        }
    }

    settlement.insert(&mut tx, user_id).await?;
    tasks::reset_weekwalk_v2_tasks_in_transaction(&mut tx, user_id, seed.end_time).await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn mark_pop_rule(pool: &SqlitePool, user_id: i64) -> Result<()> {
    sqlx::query("UPDATE user_weekwalk_v2_info SET pop_rule = 0 WHERE user_id = ?")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn select_battle(
    pool: &SqlitePool,
    user_id: i64,
    layer_id: i32,
    element_id: i32,
) -> Result<Option<WeekwalkV2BattleSelection>> {
    Ok(sqlx::query_as::<_, (i32, i32)>(
        "SELECT battle.battle_id, element.index_num
         FROM user_weekwalk_v2_battles AS battle
         JOIN user_weekwalk_v2_layers AS layer
           ON layer.user_id = battle.user_id AND layer.layer_id = battle.layer_id
         JOIN user_weekwalk_v2_elements AS element
           ON element.user_id = battle.user_id
          AND element.layer_id = battle.layer_id
          AND element.element_id = battle.element_id
         WHERE battle.user_id = ? AND battle.layer_id = ? AND battle.element_id = ?
           AND layer.unlock = 1 AND battle.status = 0
           AND element.visible = 1 AND element.finish = 0",
    )
    .bind(user_id)
    .bind(layer_id)
    .bind(element_id)
    .fetch_optional(pool)
    .await?
    .map(|(battle_id, battle_index)| WeekwalkV2BattleSelection {
        layer_id,
        element_id,
        battle_id,
        battle_index,
    }))
}

pub async fn locked_layer_hero_ids(
    pool: &SqlitePool,
    user_id: i64,
    layer_id: i32,
    excluding_battle_id: i32,
) -> Result<Vec<i32>> {
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT hero_id FROM user_weekwalk_v2_battle_heroes
         WHERE user_id = ? AND layer_id = ? AND battle_id != ?",
    )
    .bind(user_id)
    .bind(layer_id)
    .bind(excluding_battle_id)
    .fetch_all(pool)
    .await?)
}

pub async fn complete_battle(
    pool: &SqlitePool,
    user_id: i64,
    completion: WeekwalkV2BattleCompletion<'_>,
) -> Result<Option<WeekwalkV2CompletionResult>> {
    let mut tx = pool.begin().await?;
    let changed = sqlx::query(
        "UPDATE user_weekwalk_v2_battles SET status = 1
         WHERE user_id = ? AND layer_id = ? AND battle_id = ? AND element_id = ? AND status = 0
           AND EXISTS (
               SELECT 1 FROM user_weekwalk_v2_layers AS layer
               WHERE layer.user_id = user_weekwalk_v2_battles.user_id
                 AND layer.layer_id = user_weekwalk_v2_battles.layer_id
                 AND layer.unlock = 1
           )
           AND EXISTS (
               SELECT 1 FROM user_weekwalk_v2_elements AS element
               WHERE element.user_id = user_weekwalk_v2_battles.user_id
                 AND element.layer_id = user_weekwalk_v2_battles.layer_id
                 AND element.element_id = user_weekwalk_v2_battles.element_id
                 AND element.visible = 1 AND element.finish = 0
           )",
    )
    .bind(user_id)
    .bind(completion.layer_id)
    .bind(completion.battle_id)
    .bind(completion.element_id)
    .execute(&mut *tx)
    .await?
    .rows_affected();
    if changed == 0 {
        tx.rollback().await?;
        return Ok(None);
    }

    sqlx::query(
        "UPDATE user_weekwalk_v2_elements SET finish = 1
         WHERE user_id = ? AND layer_id = ? AND element_id = ?",
    )
    .bind(user_id)
    .bind(completion.layer_id)
    .bind(completion.element_id)
    .execute(&mut *tx)
    .await?;

    if let Some(reveal_element_id) = completion.reveal_element_id {
        sqlx::query(
            "UPDATE user_weekwalk_v2_elements SET visible = 1
             WHERE user_id = ? AND layer_id = ? AND element_id = ?",
        )
        .bind(user_id)
        .bind(completion.layer_id)
        .bind(reveal_element_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "DELETE FROM user_weekwalk_v2_battle_heroes
         WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
    )
    .bind(user_id)
    .bind(completion.layer_id)
    .bind(completion.battle_id)
    .execute(&mut *tx)
    .await?;
    let mut unique_heroes = Vec::new();
    for &hero_id in completion.hero_ids {
        if hero_id > 0 && !unique_heroes.contains(&hero_id) {
            unique_heroes.push(hero_id);
        }
    }
    for hero_id in unique_heroes {
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_battle_heroes (user_id, layer_id, battle_id, hero_id)
             VALUES (?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(completion.layer_id)
        .bind(completion.battle_id)
        .bind(hero_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "DELETE FROM user_weekwalk_v2_battle_skills
         WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
    )
    .bind(user_id)
    .bind(completion.layer_id)
    .bind(completion.battle_id)
    .execute(&mut *tx)
    .await?;
    let mut unique_skills = Vec::new();
    for &skill_id in completion.skill_ids {
        if skill_id > 0 && !unique_skills.contains(&skill_id) {
            unique_skills.push(skill_id);
        }
    }
    for skill_id in unique_skills {
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_battle_skills (user_id, layer_id, battle_id, skill_id)
             VALUES (?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(completion.layer_id)
        .bind(completion.battle_id)
        .bind(skill_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "DELETE FROM user_weekwalk_v2_battle_hero_stats
         WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
    )
    .bind(user_id)
    .bind(completion.layer_id)
    .bind(completion.battle_id)
    .execute(&mut *tx)
    .await?;
    for stat in completion.hero_stats {
        if stat.hero_id <= 0 {
            continue;
        }
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_battle_hero_stats
             (user_id, layer_id, battle_id, hero_id, harm, single_high_harm, hurt, heal, healed)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(user_id, layer_id, battle_id, hero_id) DO UPDATE SET
               harm = harm + excluded.harm,
               single_high_harm = MAX(single_high_harm, excluded.single_high_harm),
               hurt = hurt + excluded.hurt,
               heal = heal + excluded.heal,
               healed = healed + excluded.healed",
        )
        .bind(user_id)
        .bind(completion.layer_id)
        .bind(completion.battle_id)
        .bind(stat.hero_id)
        .bind(stat.harm)
        .bind(stat.single_high_harm)
        .bind(stat.hurt)
        .bind(stat.heal)
        .bind(stat.healed)
        .execute(&mut *tx)
        .await?;
    }

    for &(cup_id, result) in completion.cups {
        if cup_id <= 0 || result <= 0 {
            continue;
        }
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_cups (user_id, layer_id, battle_id, cup_id, result)
             VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(user_id, layer_id, battle_id, cup_id)
             DO UPDATE SET result = MAX(result, excluded.result)",
        )
        .bind(user_id)
        .bind(completion.layer_id)
        .bind(completion.battle_id)
        .bind(cup_id)
        .bind(result)
        .execute(&mut *tx)
        .await?;
    }

    let layer_complete: bool = sqlx::query_scalar(
        "SELECT NOT EXISTS(
            SELECT 1 FROM user_weekwalk_v2_battles
            WHERE user_id = ? AND layer_id = ? AND status = 0
         )",
    )
    .bind(user_id)
    .bind(completion.layer_id)
    .fetch_one(&mut *tx)
    .await?;
    if layer_complete {
        sqlx::query(
            "UPDATE user_weekwalk_v2_layers SET all_pass = 1, finished = 1
             WHERE user_id = ? AND layer_id = ?",
        )
        .bind(user_id)
        .bind(completion.layer_id)
        .execute(&mut *tx)
        .await?;
        if let Some(next_layer_id) = completion.next_layer_id {
            sqlx::query(
                "UPDATE user_weekwalk_v2_layers SET unlock = 1
                 WHERE user_id = ? AND layer_id = ?",
            )
            .bind(user_id)
            .bind(next_layer_id)
            .execute(&mut *tx)
            .await?;
        }
    }

    let season_all_pass: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM user_weekwalk_v2_layers WHERE user_id = ?)
            AND NOT EXISTS(
                SELECT 1 FROM user_weekwalk_v2_layers WHERE user_id = ? AND all_pass = 0
            )",
    )
    .bind(user_id)
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;

    let platinum_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM user_weekwalk_v2_cups WHERE user_id = ? AND result = 4",
    )
    .bind(user_id)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query(
        "UPDATE user_player_card_info
         SET weekwalk_ver2_platinum_cup = MAX(weekwalk_ver2_platinum_cup, ?)
         WHERE user_id = ?",
    )
    .bind(i32::try_from(platinum_count).unwrap_or(i32::MAX))
    .bind(user_id)
    .execute(&mut *tx)
    .await?;

    let task_updates = tasks::sync_weekwalk_v2_tasks_in_transaction(&mut tx, user_id).await?;
    battle::finish_fight_instance_in_transaction(&mut tx, user_id, completion.fight_id).await?;
    tx.commit().await?;
    Ok(Some(WeekwalkV2CompletionResult {
        task_updates,
        season_all_pass,
    }))
}

pub async fn reset_layer(
    pool: &SqlitePool,
    user_id: i64,
    layer_id: i32,
    battle_id: Option<i32>,
) -> Result<bool> {
    let mut tx = pool.begin().await?;
    let unlocked: Option<bool> = sqlx::query_scalar(
        "SELECT unlock FROM user_weekwalk_v2_layers WHERE user_id = ? AND layer_id = ?",
    )
    .bind(user_id)
    .bind(layer_id)
    .fetch_optional(&mut *tx)
    .await?;
    if unlocked != Some(true) {
        tx.rollback().await?;
        return Ok(false);
    }

    let target_battles: Vec<(i32, i32)> = match battle_id.filter(|&id| id > 0) {
        Some(battle_id) => {
            sqlx::query_as(
                "SELECT battle_id, element_id FROM user_weekwalk_v2_battles
                 WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
            )
            .bind(user_id)
            .bind(layer_id)
            .bind(battle_id)
            .fetch_all(&mut *tx)
            .await?
        }
        None => {
            sqlx::query_as(
                "SELECT battle_id, element_id FROM user_weekwalk_v2_battles
                 WHERE user_id = ? AND layer_id = ?",
            )
            .bind(user_id)
            .bind(layer_id)
            .fetch_all(&mut *tx)
            .await?
        }
    };
    if target_battles.is_empty() {
        tx.rollback().await?;
        return Ok(false);
    }

    for (target_battle_id, element_id) in target_battles {
        sqlx::query(
            "UPDATE user_weekwalk_v2_battles SET status = 0
             WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
        )
        .bind(user_id)
        .bind(layer_id)
        .bind(target_battle_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM user_weekwalk_v2_battle_heroes
             WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
        )
        .bind(user_id)
        .bind(layer_id)
        .bind(target_battle_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM user_weekwalk_v2_battle_skills
             WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
        )
        .bind(user_id)
        .bind(layer_id)
        .bind(target_battle_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "DELETE FROM user_weekwalk_v2_battle_hero_stats
             WHERE user_id = ? AND layer_id = ? AND battle_id = ?",
        )
        .bind(user_id)
        .bind(layer_id)
        .bind(target_battle_id)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE user_weekwalk_v2_elements SET finish = 0
             WHERE user_id = ? AND layer_id = ? AND element_id = ?",
        )
        .bind(user_id)
        .bind(layer_id)
        .bind(element_id)
        .execute(&mut *tx)
        .await?;
    }

    if battle_id.filter(|&id| id > 0).is_none() {
        sqlx::query(
            "UPDATE user_weekwalk_v2_elements SET visible = CASE WHEN index_num = 1 THEN 1 ELSE 0 END
             WHERE user_id = ? AND layer_id = ?",
        )
        .bind(user_id)
        .bind(layer_id)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        "UPDATE user_weekwalk_v2_layers SET all_pass = 0
         WHERE user_id = ? AND layer_id = ?",
    )
    .bind(user_id)
    .bind(layer_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(true)
}

pub async fn mark_layer_finished_shown(
    pool: &SqlitePool,
    user_id: i64,
    layer_id: i32,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE user_weekwalk_v2_layers SET show_finished = 1
         WHERE user_id = ? AND layer_id = ? AND all_pass = 1",
    )
    .bind(user_id)
    .bind(layer_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn set_battle_group(
    pool: &SqlitePool,
    user_id: i64,
    layer_id: i32,
    battle_id: i32,
    select: i32,
) -> Result<bool> {
    let result = sqlx::query(
        "UPDATE user_weekwalk_v2_battles SET hero_group_select = ?
         WHERE user_id = ? AND layer_id = ? AND battle_id = ? AND status = 0
           AND EXISTS (
               SELECT 1 FROM user_weekwalk_v2_layers AS layer
               WHERE layer.user_id = user_weekwalk_v2_battles.user_id
                 AND layer.layer_id = user_weekwalk_v2_battles.layer_id
                 AND layer.unlock = 1
           )
           AND EXISTS (
               SELECT 1 FROM user_weekwalk_v2_elements AS element
               WHERE element.user_id = user_weekwalk_v2_battles.user_id
                 AND element.layer_id = user_weekwalk_v2_battles.layer_id
                 AND element.element_id = user_weekwalk_v2_battles.element_id
                 AND element.visible = 1 AND element.finish = 0
           )",
    )
    .bind(select)
    .bind(user_id)
    .bind(layer_id)
    .bind(battle_id)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

pub async fn unlocked_layer_ids(pool: &SqlitePool, user_id: i64) -> Result<Vec<i32>> {
    Ok(sqlx::query_scalar(
        "SELECT layer_id FROM user_weekwalk_v2_layers
         WHERE user_id = ? AND unlock = 1",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?)
}

pub async fn replace_snapshot_skills(
    pool: &SqlitePool,
    user_id: i64,
    snapshot_no: i32,
    skill_ids: &[i32],
) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query(
        "INSERT INTO user_weekwalk_v2_snapshots (user_id, snapshot_no) VALUES (?, ?)
         ON CONFLICT(user_id, snapshot_no) DO NOTHING",
    )
    .bind(user_id)
    .bind(snapshot_no)
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "DELETE FROM user_weekwalk_v2_snapshot_skills WHERE user_id = ? AND snapshot_no = ?",
    )
    .bind(user_id)
    .bind(snapshot_no)
    .execute(&mut *tx)
    .await?;
    for skill_id in skill_ids {
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_snapshot_skills (user_id, snapshot_no, skill_id)
             VALUES (?, ?, ?)",
        )
        .bind(user_id)
        .bind(snapshot_no)
        .bind(skill_id)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}
