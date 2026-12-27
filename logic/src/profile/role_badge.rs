use super::ProfileManager;
use crate::error::AppError;
use database::db::game::role_badge;
use sonettobuf::{
    Act229HeroNo, RoleBadgeGetInfoReply, RoleBadgeInfo, RoleBadgeRecord, RoleBadgeUpdatePush,
    RoleBadgeWear, RoleBadgeWearReply,
};
use sqlx::SqlitePool;
use std::collections::BTreeMap;

const ROLE_BADGE_DUNGEON_TYPE_ACT229: &str = "4";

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

    pub async fn sync_act229_dungeon_badges(
        &self,
        db: &SqlitePool,
        activity_id: i32,
    ) -> Result<Option<RoleBadgeUpdatePush>, AppError> {
        let rows = sqlx::query_as::<_, (i32, String)>(
            "SELECT star, heroes_json
             FROM user_activity229_stages
             WHERE user_id = ? AND activity_id = ?",
        )
        .bind(self.player_id)
        .bind(activity_id)
        .fetch_all(db)
        .await?;

        let total_stars: i32 = rows.iter().map(|(star, _)| (*star).max(0)).sum();
        if total_stars <= 0 {
            return Ok(None);
        }

        let mut hero_ids = Vec::new();
        for (_, heroes_json) in rows {
            for hero in serde_json::from_str::<Vec<Act229HeroNo>>(&heroes_json)? {
                if let Some(hero_id) = hero.hero_id
                    && !hero_ids.contains(&hero_id)
                {
                    hero_ids.push(hero_id);
                }
            }
        }
        let hero_uids = role_badge::hero_uids_by_hero_ids(db, self.player_id, &hero_ids).await?;
        if hero_uids.is_empty() {
            return Ok(None);
        }

        let mut by_hero = BTreeMap::<i64, RoleBadgeRecord>::new();
        for badge in config::configs::get().role_badge.iter().filter(|row| {
            row.listener_type == "DungeonResult"
                && row.listener_param == ROLE_BADGE_DUNGEON_TYPE_ACT229
        }) {
            for record in role_badge::upsert_badge_progress(
                db,
                self.player_id,
                &hero_uids,
                badge.id,
                total_stars,
                badge.max_progress,
            )
            .await?
            {
                let Some(hero_uid) = record.hero_uid else {
                    continue;
                };
                by_hero
                    .entry(hero_uid)
                    .or_insert_with(|| RoleBadgeRecord {
                        hero_uid: Some(hero_uid),
                        badges: Vec::new(),
                        wears: Vec::new(),
                    })
                    .badges
                    .extend(record.badges);
            }
        }

        let records = by_hero.into_values().collect::<Vec<_>>();
        Ok((!records.is_empty()).then_some(RoleBadgeUpdatePush { records }))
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

    #[tokio::test]
    async fn act229_dungeon_badges_progress_monotonically_and_finish_at_max() {
        let db = test_db().await;
        sqlx::query(
            "INSERT INTO heroes (
                uid, user_id, hero_id, create_time, level, exp, rank, breakthrough,
                skin, faith, active_skill_level, ex_skill_level, is_new, talent,
                default_equip_uid, duplicate_count, use_talent_template_id,
                destiny_rank, destiny_level, destiny_stone, red_dot, extra_str
             ) VALUES (102, 7, 3004, 0, 1, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, '')",
        )
        .execute(&db)
        .await
        .unwrap();
        let manager = ProfileManager::new(7);

        // Stage 1 cleared with 3 stars by hero 3003 (uid 101).
        sqlx::query(
            "INSERT INTO user_activity229_stages (user_id, activity_id, stage_id, star, heroes_json)
             VALUES (7, 14010, 1, 3, '[{\"heroId\":3003,\"equipUids\":[]}]')",
        )
        .execute(&db)
        .await
        .unwrap();
        let push1 = manager
            .sync_act229_dungeon_badges(&db, 14010)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(push1.records.len(), 1);
        assert_eq!(push1.records[0].hero_uid, Some(101));
        assert_eq!(push1.records[0].badges[0].id, Some(10000401));
        assert_eq!(push1.records[0].badges[0].progress, Some(3));
        assert_eq!(
            push1.records[0].badges[0].status,
            Some(role_badge::ROLE_BADGE_STATUS_PROCESSING)
        );

        // Re-syncing with unchanged stars produces no push.
        assert!(
            manager
                .sync_act229_dungeon_badges(&db, 14010)
                .await
                .unwrap()
                .is_none()
        );

        // Stage 2 cleared with 9 stars (total 12 = max) by hero 3004 (uid 102): both heroes reach Finish (3).
        sqlx::query(
            "INSERT INTO user_activity229_stages (user_id, activity_id, stage_id, star, heroes_json)
             VALUES (7, 14010, 2, 9, '[{\"heroId\":3004,\"equipUids\":[]}]')",
        )
        .execute(&db)
        .await
        .unwrap();
        let push2 = manager
            .sync_act229_dungeon_badges(&db, 14010)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(push2.records.len(), 2);
        for record in &push2.records {
            assert_eq!(record.badges[0].id, Some(10000401));
            assert_eq!(record.badges[0].progress, Some(12));
            assert_eq!(
                record.badges[0].status,
                Some(role_badge::ROLE_BADGE_STATUS_FINISH)
            );
        }
    }
}
