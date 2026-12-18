use anyhow::Result;
use common::time::ServerTime;
use sqlx::{Sqlite, SqlitePool, Transaction};

pub async fn list_words(pool: &SqlitePool, user_id: i64) -> Result<Vec<(i32, i32)>> {
    let rows = sqlx::query_as::<_, (i32, i32)>(
        "SELECT word_id, status FROM user_sonnet_words WHERE user_id = ? ORDER BY word_id",
    )
    .bind(user_id)
    .fetch_all(pool)
    .await?;
    Ok(rows)
}

pub async fn list_words_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
) -> Result<Vec<(i32, i32)>> {
    let rows = sqlx::query_as::<_, (i32, i32)>(
        "SELECT word_id, status FROM user_sonnet_words WHERE user_id = ? ORDER BY word_id",
    )
    .bind(user_id)
    .fetch_all(&mut **tx)
    .await?;
    Ok(rows)
}

pub async fn upsert_word(pool: &SqlitePool, user_id: i64, word_id: i32, status: i32) -> Result<()> {
    let now = ServerTime::now_ms();
    sqlx::query(
        "INSERT INTO user_sonnet_words (user_id, word_id, status, updated_at)
         VALUES (?, ?, ?, ?)
         ON CONFLICT(user_id, word_id) DO UPDATE SET
            status = excluded.status,
            updated_at = excluded.updated_at",
    )
    .bind(user_id)
    .bind(word_id)
    .bind(status)
    .bind(now)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn upsert_words_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    user_id: i64,
    words: &[(i32, i32)],
) -> Result<()> {
    let now = ServerTime::now_ms();
    for &(word_id, status) in words {
        sqlx::query(
            "INSERT INTO user_sonnet_words (user_id, word_id, status, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(user_id, word_id) DO UPDATE SET
                status = excluded.status,
                updated_at = excluded.updated_at",
        )
        .bind(user_id)
        .bind(word_id)
        .bind(status)
        .bind(now)
        .execute(&mut **tx)
        .await?;
    }
    Ok(())
}
