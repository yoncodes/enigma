use common::time::ServerTime;
use sqlx::SqlitePool;
use std::collections::HashMap;

const MONTHLY_REFRESH: i32 = 3;

pub async fn get_buy_counts(pool: &SqlitePool, user_id: i64) -> sqlx::Result<HashMap<i32, i32>> {
    let rows = sqlx::query_as::<_, (i32, i32)>(
        "SELECT goods_id, buy_count
         FROM user_store_goods
         WHERE user_id = ?",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;

    Ok(rows.into_iter().collect())
}

pub async fn add_buy_count(
    pool: &SqlitePool,
    user_id: i64,
    goods_id: i32,
    count: i32,
) -> sqlx::Result<i32> {
    sqlx::query(
        "INSERT INTO user_store_goods (user_id, goods_id, buy_count)
         VALUES (?, ?, ?)
         ON CONFLICT(user_id, goods_id) DO UPDATE SET
             buy_count = buy_count + excluded.buy_count",
    )
    .bind(user_id)
    .bind(goods_id)
    .bind(count)
    .execute(pool)
    .await?;

    let buy_count = sqlx::query_scalar(
        "SELECT buy_count FROM user_store_goods
         WHERE user_id = ? AND goods_id = ?",
    )
    .bind(user_id)
    .bind(goods_id)
    .fetch_one(pool)
    .await?;

    Ok(buy_count)
}

pub async fn add_buy_count_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    user_id: i64,
    goods_id: i32,
    expected_count: i32,
    count: i32,
) -> sqlx::Result<Option<i32>> {
    let result = if expected_count == 0 {
        sqlx::query(
            "INSERT INTO user_store_goods (user_id, goods_id, buy_count)
             VALUES (?, ?, ?)
             ON CONFLICT(user_id, goods_id) DO UPDATE SET
                 buy_count = user_store_goods.buy_count + excluded.buy_count
             WHERE user_store_goods.buy_count = 0",
        )
        .bind(user_id)
        .bind(goods_id)
        .bind(count)
        .execute(&mut **tx)
        .await?
    } else {
        sqlx::query(
            "UPDATE user_store_goods SET buy_count = buy_count + ?
             WHERE user_id = ? AND goods_id = ? AND buy_count = ?",
        )
        .bind(count)
        .bind(user_id)
        .bind(goods_id)
        .bind(expected_count)
        .execute(&mut **tx)
        .await?
    };
    if result.rows_affected() != 1 {
        return Ok(None);
    }
    Ok(Some(expected_count + count))
}

pub async fn reset_monthly_counts(pool: &SqlitePool, user_id: i64, now: i64) -> sqlx::Result<i64> {
    let mut tx = pool.begin_with("BEGIN IMMEDIATE").await?;
    let last_reset: Option<i64> =
        sqlx::query_scalar("SELECT last_monthly_reset_time FROM player_state WHERE player_id = ?")
            .bind(user_id)
            .fetch_one(&mut *tx)
            .await?;
    if let Some(last_reset) = last_reset
        && ServerTime::server_month(last_reset) >= ServerTime::server_month(now)
    {
        tx.commit().await?;
        return Ok(last_reset);
    }

    for goods in config::configs::get()
        .store_goods
        .iter()
        .filter(|goods| goods.refresh_time == MONTHLY_REFRESH)
    {
        sqlx::query(
            "UPDATE user_store_goods SET buy_count = 0
             WHERE user_id = ? AND goods_id = ? AND buy_count <> 0",
        )
        .bind(user_id)
        .bind(goods.id)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("UPDATE player_state SET last_monthly_reset_time = ? WHERE player_id = ?")
        .bind(now)
        .bind(user_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(now)
}

#[cfg(test)]
mod tests;
