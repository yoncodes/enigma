use super::ProfileManager;
use crate::error::AppError;
use database::db::game::role_badge;
use sonettobuf::{RoleBadgeGetInfoReply, RoleBadgeInfo, RoleBadgeWear, RoleBadgeWearReply};
use sqlx::SqlitePool;

impl ProfileManager {
    pub async fn role_badge_info(
        &self,
        db: &SqlitePool,
    ) -> Result<RoleBadgeGetInfoReply, AppError> {
        let records = role_badge::get_records(db, self.player_id).await?;
        Ok(RoleBadgeGetInfoReply {
            info: Some(RoleBadgeInfo { records }),
        })
    }

    pub async fn wear_role_badge(
        &self,
        db: &SqlitePool,
        hero_uid: i64,
        wear: RoleBadgeWear,
    ) -> Result<RoleBadgeWearReply, AppError> {
        if !role_badge::hero_exists(db, self.player_id, hero_uid).await? {
            return Err(AppError::InvalidRequest);
        }
        let position = wear.position.ok_or(AppError::InvalidRequest)?;
        if position <= 0 {
            return Err(AppError::InvalidRequest);
        }
        let badge_id = wear.badge_id.unwrap_or(0);
        if badge_id < 0 {
            return Err(AppError::InvalidRequest);
        }
        if badge_id > 0 && config::configs::get().role_badge.get(badge_id).is_none() {
            return Err(AppError::InvalidRequest);
        }

        let wears = role_badge::set_wear(db, self.player_id, hero_uid, position, badge_id).await?;
        Ok(RoleBadgeWearReply {
            hero_uid: Some(hero_uid),
            wears,
        })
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
             VALUES (7, 'role-badge-test', 0, 0)",
        )
        .execute(&db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO heroes (
                uid, user_id, hero_id, create_time, level, exp, rank, breakthrough,
                skin, faith, active_skill_level, ex_skill_level, is_new, talent,
                default_equip_uid, duplicate_count, use_talent_template_id,
                destiny_rank, destiny_level, destiny_stone, red_dot, extra_str
             ) VALUES (101, 7, 3003, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, '')",
        )
        .execute(&db)
        .await
        .unwrap();
        db
    }

    #[tokio::test]
    async fn role_badge_wear_persists_deduplicates_and_unequips() {
        let db = test_db().await;
        let manager = ProfileManager::new(7);

        let initial = manager.role_badge_info(&db).await.unwrap();
        assert!(initial.info.unwrap().records.is_empty());

        let first = manager
            .wear_role_badge(
                &db,
                101,
                RoleBadgeWear {
                    position: Some(1),
                    badge_id: Some(10000201),
                },
            )
            .await
            .unwrap();
        assert_eq!(first.hero_uid, Some(101));
        assert_eq!(
            first.wears,
            vec![RoleBadgeWear {
                position: Some(1),
                badge_id: Some(10000201),
            }]
        );

        let moved = manager
            .wear_role_badge(
                &db,
                101,
                RoleBadgeWear {
                    position: Some(2),
                    badge_id: Some(10000201),
                },
            )
            .await
            .unwrap();
        assert_eq!(
            moved.wears,
            vec![RoleBadgeWear {
                position: Some(2),
                badge_id: Some(10000201),
            }]
        );

        let cleared = manager
            .wear_role_badge(
                &db,
                101,
                RoleBadgeWear {
                    position: Some(2),
                    badge_id: Some(0),
                },
            )
            .await
            .unwrap();
        assert!(cleared.wears.is_empty());

        assert!(
            manager
                .wear_role_badge(
                    &db,
                    999,
                    RoleBadgeWear {
                        position: Some(1),
                        badge_id: Some(10000201),
                    },
                )
                .await
                .is_err()
        );
        assert!(
            manager
                .wear_role_badge(
                    &db,
                    101,
                    RoleBadgeWear {
                        position: Some(1),
                        badge_id: Some(99999999),
                    },
                )
                .await
                .is_err()
        );
    }
}
