use crate::{error::AppError, task::TaskEvent};
use database::{
    db::game::{achievements, antiques, dialogs, player_infos},
    models::game::achievements::Achievement,
};
use sonettobuf::{
    GetAchievementInfoReply, GetAntiqueInfoReply, GetDialogInfoReply, ReadNewAchievementReply,
    RecordDialogInfoReplay, ShowAchievementReply, UpdateAchievementPush,
};
use sqlx::SqlitePool;
use std::collections::{HashMap, HashSet};

const NAMEPLATE_ACHIEVEMENT_CATEGORY: i32 = 5;
const MAX_SINGLE_SHOW_COUNT: usize = 6;
const MAX_NAMEPLATE_SHOW_COUNT: usize = 1;

#[derive(Clone, Debug)]
pub struct CollectionManager {
    pub(super) player_id: i64,
    achievements: HashMap<i32, Achievement>,
    dialogs: HashSet<i32>,
}

impl CollectionManager {
    pub fn new(player_id: i64) -> Self {
        Self {
            player_id,
            achievements: HashMap::new(),
            dialogs: HashSet::new(),
        }
    }

    pub async fn sync_task_event(
        &mut self,
        db: &SqlitePool,
        event: TaskEvent,
    ) -> Result<Vec<Achievement>, AppError> {
        let achievements = achievements::sync_event(db, self.player_id, event).await?;
        self.track(&achievements);
        Ok(achievements)
    }

    pub async fn reconcile_live_achievements(
        &mut self,
        db: &SqlitePool,
        scope: achievements::AchievementSnapshotScope,
    ) -> Result<Vec<Achievement>, AppError> {
        let achievements = achievements::reconcile_live_snapshot(db, self.player_id, scope).await?;
        self.track(&achievements);
        Ok(achievements)
    }

    pub fn track_updates(&mut self, achievements: &[Achievement]) {
        self.track(achievements);
    }

    fn track(&mut self, achievements: &[Achievement]) {
        self.achievements.extend(
            achievements
                .iter()
                .map(|achievement| (achievement.achievement_id, achievement.clone())),
        );
    }

    pub async fn achievement_info(
        &mut self,
        db: &SqlitePool,
    ) -> Result<GetAchievementInfoReply, AppError> {
        achievements::reconcile_snapshot(db, self.player_id).await?;
        let achievements = achievements::get_achievements(db, self.player_id).await?;
        self.achievements = achievements
            .iter()
            .map(|achievement| (achievement.achievement_id, achievement.clone()))
            .collect();

        Ok(GetAchievementInfoReply {
            infos: achievements.into_iter().map(Into::into).collect(),
        })
    }

    pub async fn complete_all_achievements(
        &mut self,
        db: &SqlitePool,
    ) -> Result<UpdateAchievementPush, AppError> {
        let achievements = achievements::complete_all(db, self.player_id).await?;
        self.track(&achievements);
        Ok(UpdateAchievementPush {
            infos: achievements.into_iter().map(Into::into).collect(),
        })
    }

    pub async fn read_new_achievement(
        &mut self,
        db: &SqlitePool,
        ids: Vec<i32>,
    ) -> Result<(ReadNewAchievementReply, Option<UpdateAchievementPush>), AppError> {
        let updated = achievements::clear_new_flags(db, self.player_id, ids.clone()).await?;
        for achievement in &updated {
            if let Some(cached) = self.achievements.get_mut(&achievement.achievement_id) {
                cached.is_new = false;
            }
        }

        let push = (!updated.is_empty()).then(|| UpdateAchievementPush {
            infos: updated.into_iter().map(Into::into).collect(),
        });

        Ok((ReadNewAchievementReply { ids }, push))
    }

    pub async fn show_achievement(
        &self,
        db: &SqlitePool,
        ids: Vec<i32>,
        group_id: Option<i32>,
    ) -> Result<ShowAchievementReply, AppError> {
        validate_show_achievement(db, self.player_id, &ids, group_id).await?;
        let show_achievement = encode_show_achievement(&ids, group_id);
        player_infos::set_show_achievement(db, self.player_id, show_achievement).await?;

        Ok(ShowAchievementReply { ids, group_id })
    }

    pub async fn dialog_info(&mut self, db: &SqlitePool) -> Result<GetDialogInfoReply, AppError> {
        let dialog_ids = dialogs::get_dialog_ids(db, self.player_id).await?;
        self.dialogs = dialog_ids.iter().copied().collect();

        Ok(GetDialogInfoReply { dialog_ids })
    }

    pub async fn record_dialog(
        &mut self,
        db: &SqlitePool,
        dialog_id: Option<i32>,
    ) -> Result<RecordDialogInfoReplay, AppError> {
        let dialog_id = dialog_id.ok_or(AppError::InvalidRequest)?;
        dialogs::add_dialog(db, self.player_id, dialog_id).await?;
        self.dialogs.insert(dialog_id);

        Ok(RecordDialogInfoReplay {
            dialog_id: Some(dialog_id),
        })
    }

    pub async fn antique_info(&self, db: &SqlitePool) -> Result<GetAntiqueInfoReply, AppError> {
        Ok(GetAntiqueInfoReply {
            antiques: antiques::get_user_antiques(db, self.player_id)
                .await?
                .into_iter()
                .map(Into::into)
                .collect(),
        })
    }
}

async fn validate_show_achievement(
    db: &SqlitePool,
    player_id: i64,
    ids: &[i32],
    group_id: Option<i32>,
) -> Result<(), AppError> {
    if ids.is_empty() {
        return Ok(());
    }

    let group_id = group_id.unwrap_or_default();
    if group_id < 0 {
        return Err(AppError::InvalidRequest);
    }

    let finished = achievements::finished_task_ids(db, player_id).await?;
    let tables = config::configs::get();
    let mut seen_tasks = HashSet::with_capacity(ids.len());
    let mut seen_achievements = HashSet::with_capacity(ids.len());
    let mut nameplate_count = 0usize;

    for &task_id in ids {
        if !seen_tasks.insert(task_id) || !finished.contains(&task_id) {
            return Err(AppError::InvalidRequest);
        }
        let task = tables
            .achievement_task
            .get(task_id)
            .ok_or(AppError::InvalidRequest)?;
        let achievement = tables
            .achievement
            .get(task.achievement_id)
            .ok_or(AppError::InvalidRequest)?;
        if achievement.category == achievements::HIDDEN_ACHIEVEMENT_CATEGORY
            || !seen_achievements.insert(achievement.id)
        {
            return Err(AppError::InvalidRequest);
        }
        if achievement.category == NAMEPLATE_ACHIEVEMENT_CATEGORY {
            nameplate_count += 1;
        }
        if group_id > 0 && achievement.group_id != group_id {
            return Err(AppError::InvalidRequest);
        }
    }

    if group_id > 0 {
        if nameplate_count > 0 {
            return Err(AppError::InvalidRequest);
        }
    } else if nameplate_count > 0 {
        if nameplate_count != ids.len() || ids.len() > MAX_NAMEPLATE_SHOW_COUNT {
            return Err(AppError::InvalidRequest);
        }
    } else if ids.len() > MAX_SINGLE_SHOW_COUNT {
        return Err(AppError::InvalidRequest);
    }

    Ok(())
}

fn encode_show_achievement(ids: &[i32], group_id: Option<i32>) -> String {
    if ids.is_empty() {
        return String::new();
    }

    let tag = if group_id.unwrap_or_default() == 0 {
        "1"
    } else {
        "2"
    };
    let ids = ids.iter().map(i32::to_string).collect::<Vec<_>>().join("#");

    format!("{tag}:{ids}")
}

#[cfg(test)]
mod tests {
    use super::{CollectionManager, NAMEPLATE_ACHIEVEMENT_CATEGORY, encode_show_achievement};
    use database::db::game::achievements;
    use sqlx::sqlite::SqlitePoolOptions;
    use std::collections::HashSet;

    #[test]
    fn encodes_single_and_group_display_strings() {
        assert_eq!(encode_show_achievement(&[1, 2], Some(0)), "1:1#2");
        assert_eq!(encode_show_achievement(&[3, 4], Some(12)), "2:3#4");
        assert_eq!(encode_show_achievement(&[], Some(12)), "");
    }

    #[tokio::test]
    async fn show_achievement_validates_ownership_hidden_limits_and_group_membership() {
        let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data_dir);
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        database::run_migrations(&pool).await.unwrap();
        let player_id = 77;
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at) VALUES (?, 'show-ach', 0, 0)",
        )
        .bind(player_id)
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query("INSERT INTO player_info (player_id, created_at, updated_at) VALUES (?, 0, 0)")
            .bind(player_id)
            .execute(&pool)
            .await
            .unwrap();

        let tables = config::configs::get();
        let mut seen_ach = HashSet::new();
        let singles: Vec<i32> = tables
            .achievement_task
            .iter()
            .filter_map(|task| {
                let ach = tables.achievement.get(task.achievement_id)?;
                if ach.category != achievements::HIDDEN_ACHIEVEMENT_CATEGORY
                    && ach.category != NAMEPLATE_ACHIEVEMENT_CATEGORY
                    && seen_ach.insert(ach.id)
                {
                    Some(task.id)
                } else {
                    None
                }
            })
            .take(7)
            .collect();
        let hidden_task = tables
            .achievement_task
            .iter()
            .find(|task| achievements::is_hidden_achievement_task(task.id))
            .unwrap()
            .id;
        let nameplates: Vec<i32> = tables
            .achievement_task
            .iter()
            .filter_map(|task| {
                let ach = tables.achievement.get(task.achievement_id)?;
                (ach.category == NAMEPLATE_ACHIEVEMENT_CATEGORY && seen_ach.insert(ach.id))
                    .then_some(task.id)
            })
            .take(2)
            .collect();
        let group_task = tables
            .achievement_task
            .iter()
            .find_map(|task| {
                let ach = tables.achievement.get(task.achievement_id)?;
                (ach.group_id > 0
                    && ach.category != achievements::HIDDEN_ACHIEVEMENT_CATEGORY
                    && ach.category != NAMEPLATE_ACHIEVEMENT_CATEGORY)
                    .then_some((task.id, ach.group_id))
            })
            .unwrap();

        let manager = CollectionManager::new(player_id);

        assert!(
            manager
                .show_achievement(&pool, vec![singles[0]], Some(0))
                .await
                .is_err()
        );

        for &task_id in singles
            .iter()
            .chain(nameplates.iter())
            .chain([&hidden_task, &group_task.0])
        {
            sqlx::query(
                "INSERT OR REPLACE INTO user_achievements
                 (user_id, achievement_id, progress, has_finish, is_new, finish_time, created_at, updated_at)
                 VALUES (?, ?, 1, 1, 0, 1, 1, 1)",
            )
            .bind(player_id)
            .bind(task_id)
            .execute(&pool)
            .await
            .unwrap();
        }

        assert!(
            manager
                .show_achievement(&pool, vec![hidden_task], Some(0))
                .await
                .is_err()
        );
        assert!(
            manager
                .show_achievement(&pool, vec![singles[0], singles[0]], Some(0))
                .await
                .is_err()
        );
        assert!(
            manager
                .show_achievement(&pool, singles.clone(), Some(0))
                .await
                .is_err()
        );
        if nameplates.len() == 2 {
            assert!(
                manager
                    .show_achievement(&pool, nameplates.clone(), Some(0))
                    .await
                    .is_err()
            );
        }
        if let Some(&plate) = nameplates.first() {
            assert!(
                manager
                    .show_achievement(&pool, vec![plate, singles[0]], Some(0))
                    .await
                    .is_err()
            );
            assert!(
                manager
                    .show_achievement(&pool, vec![plate], Some(0))
                    .await
                    .is_ok()
            );
        }
        assert!(
            manager
                .show_achievement(&pool, vec![group_task.0], Some(group_task.1 + 999))
                .await
                .is_err()
        );
        assert!(
            manager
                .show_achievement(&pool, vec![group_task.0], Some(group_task.1))
                .await
                .is_ok()
        );
        assert!(
            manager
                .show_achievement(&pool, singles[..6].to_vec(), Some(0))
                .await
                .is_ok()
        );
        assert!(
            manager
                .show_achievement(&pool, Vec::new(), Some(0))
                .await
                .is_ok()
        );
    }
}
