use anyhow::Result;
use sonettobuf::{RoleBadge, RoleBadgeRecord, RoleBadgeWear};
use sqlx::{Executor, Sqlite, SqlitePool};
use std::collections::BTreeMap;

pub async fn hero_exists(pool: &SqlitePool, user_id: i64, hero_uid: i64) -> Result<bool> {
    let exists =
        sqlx::query_scalar::<_, i64>("SELECT 1 FROM heroes WHERE user_id = ? AND uid = ? LIMIT 1")
            .bind(user_id)
            .bind(hero_uid)
            .fetch_optional(pool)
            .await?
            .is_some();
    Ok(exists)
}

pub async fn get_records(pool: &SqlitePool, user_id: i64) -> Result<Vec<RoleBadgeRecord>> {
    let badge_rows = sqlx::query_as::<_, (i64, i32, i32, i32)>(
        "SELECT hero_uid, badge_id, progress, status
         FROM user_role_badges
         WHERE user_id = ?
         ORDER BY hero_uid, badge_id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let wear_rows = sqlx::query_as::<_, (i64, i32, i32)>(
        "SELECT hero_uid, position, badge_id
         FROM user_role_badge_wears
         WHERE user_id = ?
         ORDER BY hero_uid, position",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    let mut by_hero = BTreeMap::<i64, (Vec<RoleBadge>, Vec<RoleBadgeWear>)>::new();
    for (hero_uid, badge_id, progress, status) in badge_rows {
        by_hero.entry(hero_uid).or_default().0.push(RoleBadge {
            id: Some(badge_id),
            progress: Some(progress),
            status: Some(status),
        });
    }
    for (hero_uid, position, badge_id) in wear_rows {
        by_hero.entry(hero_uid).or_default().1.push(RoleBadgeWear {
            position: Some(position),
            badge_id: Some(badge_id),
        });
    }

    Ok(by_hero
        .into_iter()
        .map(|(hero_uid, (badges, wears))| RoleBadgeRecord {
            hero_uid: Some(hero_uid),
            badges,
            wears,
        })
        .collect())
}

pub async fn get_wears_for_hero<'e, E>(
    executor: E,
    user_id: i64,
    hero_uid: i64,
) -> Result<Vec<RoleBadgeWear>>
where
    E: Executor<'e, Database = Sqlite>,
{
    let rows = sqlx::query_as::<_, (i32, i32)>(
        "SELECT position, badge_id
         FROM user_role_badge_wears
         WHERE user_id = ? AND hero_uid = ?
         ORDER BY position",
    )
    .bind(user_id)
    .bind(hero_uid)
    .fetch_all(executor)
    .await?;

    Ok(rows
        .into_iter()
        .map(|(position, badge_id)| RoleBadgeWear {
            position: Some(position),
            badge_id: Some(badge_id),
        })
        .collect())
}

pub async fn set_wear(
    pool: &SqlitePool,
    user_id: i64,
    hero_uid: i64,
    position: i32,
    badge_id: i32,
) -> Result<Vec<RoleBadgeWear>> {
    let mut tx = pool.begin().await?;
    if badge_id == 0 {
        sqlx::query(
            "DELETE FROM user_role_badge_wears
             WHERE user_id = ? AND hero_uid = ? AND position = ?",
        )
        .bind(user_id)
        .bind(hero_uid)
        .bind(position)
        .execute(&mut *tx)
        .await?;
    } else {
        sqlx::query(
            "DELETE FROM user_role_badge_wears
             WHERE user_id = ? AND hero_uid = ? AND badge_id = ?",
        )
        .bind(user_id)
        .bind(hero_uid)
        .bind(badge_id)
        .execute(&mut *tx)
        .await?;

        sqlx::query(
            "INSERT OR REPLACE INTO user_role_badge_wears
                (user_id, hero_uid, position, badge_id)
             VALUES (?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(hero_uid)
        .bind(position)
        .bind(badge_id)
        .execute(&mut *tx)
        .await?;
    }

    let wears = get_wears_for_hero(&mut *tx, user_id, hero_uid).await?;
    tx.commit().await?;
    Ok(wears)
}
