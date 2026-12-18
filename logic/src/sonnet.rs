use crate::error::AppError;
use database::db::game::{dungeons, sonnet};
use sonettobuf::{
    SonnetConsumeWordReply, SonnetGetInfoReply, SonnetNo, SonnetUseWordReply, SonnetWordNo,
};
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashSet};

pub const WORD_STATUS_LOCKED: i32 = 0;
pub const WORD_STATUS_UNLOCKED: i32 = 1;
pub const WORD_STATUS_USED: i32 = 2;
pub const WORD_STATUS_CONSUMED: i32 = 3;

#[derive(Clone, Copy, Debug)]
pub struct SonnetManager {
    player_id: i64,
}

impl SonnetManager {
    pub fn new(player_id: i64) -> Self {
        Self { player_id }
    }

    pub async fn get_info(self, db: &SqlitePool) -> Result<SonnetGetInfoReply, AppError> {
        let _ = sync_from_completed_elements(db, self.player_id).await?;
        let words = sonnet::list_words(db, self.player_id)
            .await?
            .into_iter()
            .map(to_word_no)
            .collect();

        Ok(SonnetGetInfoReply {
            sonnet: Some(SonnetNo { words }),
        })
    }

    pub async fn on_map_element_completed(
        self,
        db: &SqlitePool,
        element_id: i32,
    ) -> Result<Vec<SonnetWordNo>, AppError> {
        let word_ids = config::configs::get()
            .sonnet_words
            .iter()
            .filter(|row| row.element_id == element_id)
            .map(|row| row.id)
            .collect::<Vec<_>>();
        if word_ids.is_empty() {
            return Ok(Vec::new());
        }

        let mut tx = db.begin().await?;
        let existing = sonnet::list_words_in_transaction(&mut tx, self.player_id)
            .await?
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let mut updates = Vec::new();
        for word_id in word_ids {
            let status = existing
                .get(&word_id)
                .copied()
                .unwrap_or(WORD_STATUS_LOCKED);
            if status == WORD_STATUS_LOCKED {
                updates.push((word_id, WORD_STATUS_UNLOCKED));
            }
        }
        if !updates.is_empty() {
            sonnet::upsert_words_in_transaction(&mut tx, self.player_id, &updates).await?;
        }
        tx.commit().await?;

        Ok(updates.into_iter().map(to_word_no).collect())
    }

    pub async fn use_word(
        self,
        db: &SqlitePool,
        word_id: i32,
    ) -> Result<(SonnetUseWordReply, Vec<SonnetWordNo>), AppError> {
        if config::configs::get().sonnet_words.get(word_id).is_none() {
            return Err(AppError::InvalidRequest);
        }
        let _ = sync_from_completed_elements(db, self.player_id).await?;

        let mut tx = db.begin().await?;
        let existing = sonnet::list_words_in_transaction(&mut tx, self.player_id)
            .await?
            .into_iter()
            .collect::<BTreeMap<_, _>>();
        let current = existing
            .get(&word_id)
            .copied()
            .unwrap_or(WORD_STATUS_LOCKED);
        if !matches!(current, WORD_STATUS_UNLOCKED | WORD_STATUS_USED) {
            return Err(AppError::InvalidRequest);
        }
        if current != WORD_STATUS_USED {
            sonnet::upsert_words_in_transaction(
                &mut tx,
                self.player_id,
                &[(word_id, WORD_STATUS_USED)],
            )
            .await?;
        }
        tx.commit().await?;

        Ok((
            SonnetUseWordReply { id: Some(word_id) },
            vec![to_word_no((word_id, WORD_STATUS_USED))],
        ))
    }

    pub async fn consume_words(
        self,
        db: &SqlitePool,
    ) -> Result<(SonnetConsumeWordReply, Vec<SonnetWordNo>), AppError> {
        let mut tx = db.begin().await?;
        let existing = sonnet::list_words_in_transaction(&mut tx, self.player_id).await?;
        let mut updates = Vec::new();
        let mut all_words = Vec::with_capacity(existing.len());
        for (word_id, status) in existing {
            if status == WORD_STATUS_USED {
                updates.push((word_id, WORD_STATUS_CONSUMED));
                all_words.push(to_word_no((word_id, WORD_STATUS_CONSUMED)));
            } else {
                all_words.push(to_word_no((word_id, status)));
            }
        }
        if !updates.is_empty() {
            sonnet::upsert_words_in_transaction(&mut tx, self.player_id, &updates).await?;
        }
        tx.commit().await?;

        Ok((
            SonnetConsumeWordReply { words: all_words },
            updates.into_iter().map(to_word_no).collect(),
        ))
    }
}

pub async fn sync_from_completed_elements(
    db: &SqlitePool,
    player_id: i64,
) -> Result<Vec<SonnetWordNo>, AppError> {
    let sonnet_words = &config::configs::get().sonnet_words;
    if sonnet_words.is_empty() {
        return Ok(Vec::new());
    }
    let finished = dungeons::get_finished_elements(db, player_id)
        .await?
        .into_iter()
        .collect::<HashSet<_>>();

    let mut tx = db.begin().await?;
    let existing = sonnet::list_words_in_transaction(&mut tx, player_id)
        .await?
        .into_iter()
        .collect::<BTreeMap<_, _>>();
    let mut updates = Vec::new();
    for row in sonnet_words.iter() {
        if finished.contains(&row.element_id)
            && existing.get(&row.id).copied().unwrap_or(WORD_STATUS_LOCKED) == WORD_STATUS_LOCKED
        {
            updates.push((row.id, WORD_STATUS_UNLOCKED));
        }
    }
    if !updates.is_empty() {
        sonnet::upsert_words_in_transaction(&mut tx, player_id, &updates).await?;
    }
    tx.commit().await?;

    Ok(updates.into_iter().map(to_word_no).collect())
}

fn to_word_no((id, status): (i32, i32)) -> SonnetWordNo {
    SonnetWordNo {
        id: Some(id),
        status: Some(status),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn test_db() -> SqlitePool {
        config::init(&format!(
            "{}/../data/excel2json",
            env!("CARGO_MANIFEST_DIR")
        ))
        .unwrap();
        let db = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        database::run_migrations(&db).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at)
             VALUES (1, 'sonnet-test', 0, 0)",
        )
        .execute(&db)
        .await
        .unwrap();
        db
    }

    #[tokio::test]
    async fn sonnet_word_lifecycle_from_element_completion_to_consume() {
        let db = test_db().await;
        let mgr = SonnetManager::new(1);

        // Locked words cannot be used yet.
        assert!(matches!(
            mgr.use_word(&db, 1).await,
            Err(AppError::InvalidRequest)
        ));

        // Completing element 3130501 unlocks words 1, 2, 3.
        let unlocked = mgr.on_map_element_completed(&db, 3130501).await.unwrap();
        assert_eq!(unlocked.len(), 3);
        assert_eq!(unlocked[0].id, Some(1));
        assert_eq!(unlocked[0].status, Some(WORD_STATUS_UNLOCKED));

        // Mark element 3130502 finished in DB and verify get_info syncs words 4, 5, 6.
        sqlx::query(
            "INSERT INTO user_dungeon_elements (user_id, element_id, is_finished, puzzle_progress, element_record, puzzle_updated_at)
             VALUES (1, 3130502, 1, '', '', 0)",
        )
        .execute(&db)
        .await
        .unwrap();

        let info = mgr.get_info(&db).await.unwrap();
        let words = info.sonnet.unwrap().words;
        assert_eq!(words.len(), 6);
        assert!(words.iter().all(|w| w.status == Some(WORD_STATUS_UNLOCKED)));

        // Use word 1 and word 2, then consume.
        let (use_reply, use_push) = mgr.use_word(&db, 1).await.unwrap();
        assert_eq!(use_reply.id, Some(1));
        assert_eq!(use_push[0].status, Some(WORD_STATUS_USED));
        mgr.use_word(&db, 2).await.unwrap();

        let (consume_reply, consume_push) = mgr.consume_words(&db).await.unwrap();
        assert_eq!(consume_push.len(), 2);
        assert!(
            consume_push
                .iter()
                .all(|w| w.status == Some(WORD_STATUS_CONSUMED))
        );
        assert_eq!(consume_reply.words.len(), 6);
        assert_eq!(consume_reply.words[0].status, Some(WORD_STATUS_CONSUMED));
        assert_eq!(consume_reply.words[2].status, Some(WORD_STATUS_UNLOCKED));

        // Already consumed word cannot be re-used.
        assert!(matches!(
            mgr.use_word(&db, 1).await,
            Err(AppError::InvalidRequest)
        ));
    }
}
