use anyhow::Result;
use common::time::ServerTime;
use sqlx::{Sqlite, SqlitePool, Transaction};

pub async fn get_state_json(pool: &SqlitePool, user_id: i64) -> Result<Option<String>> {
    let state = sqlx::query_scalar("SELECT state_json FROM user_college_state WHERE user_id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await?;
    Ok(state)
}

pub async fn get_state_json_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> Result<Option<String>> {
    let state = sqlx::query_scalar("SELECT state_json FROM user_college_state WHERE user_id = ?")
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await?;
    Ok(state)
}

pub async fn save_state_json(pool: &SqlitePool, user_id: i64, state_json: &str) -> Result<()> {
    let now = ServerTime::now_ms();
    sqlx::query(
        "INSERT INTO user_college_state (user_id, state_json, updated_at)
         VALUES (?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET
            state_json = excluded.state_json,
            updated_at = excluded.updated_at",
    )
    .bind(user_id)
    .bind(state_json)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn save_state_json_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    state_json: &str,
) -> Result<()> {
    let now = ServerTime::now_ms();
    sqlx::query(
        "INSERT INTO user_college_state (user_id, state_json, updated_at)
         VALUES (?, ?, ?)
         ON CONFLICT(user_id) DO UPDATE SET
            state_json = excluded.state_json,
            updated_at = excluded.updated_at",
    )
    .bind(user_id)
    .bind(state_json)
    .bind(now)
    .execute(&mut **tx)
    .await?;
    Ok(())
}
