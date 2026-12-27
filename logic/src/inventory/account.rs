use super::InventoryManager;
use crate::error::AppError;
use database::db::game::{power_maker, unlock_voucher};
use sonettobuf::{GetPowerMakerInfoReply, GetUnlockVoucherInfoReply};
use sqlx::SqlitePool;

impl InventoryManager {
    pub async fn unlock_voucher_info(
        self,
        db: &SqlitePool,
    ) -> Result<GetUnlockVoucherInfoReply, AppError> {
        Ok(GetUnlockVoucherInfoReply {
            vouchers: unlock_voucher::get_unlock_vouchers(db, self.player_id).await?,
        })
    }

    pub async fn power_maker_info(
        self,
        db: &SqlitePool,
        is_login: bool,
        is_auto_use: bool,
    ) -> Result<(GetPowerMakerInfoReply, bool), AppError> {
        let auto_used = if is_auto_use {
            super::power::auto_use_expired_power_items(db, self.player_id)
                .await?
                .used
                .unwrap_or(false)
        } else {
            false
        };
        let state = power_maker::take_state(db, self.player_id, is_login).await?;
        Ok((
            GetPowerMakerInfoReply {
                status: Some(state.status),
                next_remain_second: Some(state.next_remain_second),
                make_count: Some(state.make_count),
                logout_second: Some(state.logout_second),
                power_maker_items: power_maker::get_maker_items(db, self.player_id).await?,
            },
            auto_used,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn power_maker_only_reports_offline_progress_during_login() {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        database::run_migrations(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at) VALUES (12, 'power', 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO user_power_maker_state
             (user_id, status, next_remain_second, make_count, logout_second)
             VALUES (12, 1, 36123, 28, 5866693)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let manager = InventoryManager::new(12);
        let (login, _) = manager.power_maker_info(&pool, true, false).await.unwrap();
        let (refresh, _) = manager.power_maker_info(&pool, false, false).await.unwrap();
        assert_eq!((login.make_count, refresh.make_count), (Some(28), Some(0)));
    }

    #[tokio::test]
    async fn power_maker_is_auto_use_converts_expired_power_items() {
        let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data_dir);
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        database::run_migrations(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at) VALUES (13, 'auto-power', 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO currencies (user_id, currency_id, quantity) VALUES (13, 4, 10)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "INSERT INTO power_items (uid, user_id, item_id, quantity, expire_time) VALUES (9001, 13, 31, 1, 1)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let manager = InventoryManager::new(13);
        let (_, auto_used) = manager.power_maker_info(&pool, false, true).await.unwrap();
        assert!(auto_used);
        let stamina: i32 = sqlx::query_scalar(
            "SELECT quantity FROM currencies WHERE user_id = 13 AND currency_id = 4",
        )
        .fetch_one(&pool)
        .await
        .unwrap();
        assert!(stamina > 10);
    }
}
