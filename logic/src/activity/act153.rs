use super::*;
use common::time::ServerTime;
use database::db::game::activity_state::{self, ActivityStateKind, ActivityStateSet};
use sonettobuf::{Act153CountChangePush, Get153InfosReply};
use sqlx::{Sqlite, SqlitePool, Transaction};

const ACT153_ENTRY_ID: i32 = 0;
pub const ACT153_DROP_TYPE: i32 = 4;

pub struct Act153DungeonBonus {
    pub double_runs: i32,
    pub extra_bonus: String,
    pub push: Act153CountChangePush,
}

pub async fn act153_infos(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    now_ms: i64,
) -> Result<Get153InfosReply, AppError> {
    let activity_id = activity_id
        .or_else(|| active_act153_activity_id_at(now_ms))
        .unwrap_or_else(latest_act153_activity_id);
    let states =
        activity_state::get(db, player_id, activity_id, ActivityStateKind::Act153Count).await?;
    let (total_count, daily_count) = decode_counts(states.get(&ACT153_ENTRY_ID), now_ms);

    Ok(Get153InfosReply {
        activity_id: Some(activity_id),
        total_count: Some(total_count as u32),
        daily_count: Some(daily_count as u32),
    })
}

pub async fn consume_act153_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    episode_id: i32,
    eligible_runs: i32,
    now_ms: i64,
) -> Result<Option<Act153DungeonBonus>, AppError> {
    if eligible_runs <= 0 {
        return Ok(None);
    }
    let Some(now_u64) = u64::try_from(now_ms).ok() else {
        return Ok(None);
    };

    let tables = config::configs::get();
    let Some((config_row, bonus_row)) = tables.activity153.iter().find_map(|row| {
        if !catalog::is_activity_online_at(row.activity_id, now_u64) {
            return None;
        }
        let bonus = tables
            .activity153_extra_bonus
            .iter()
            .find(|entry| entry.activity_id == row.activity_id && entry.episode_id == episode_id)?;
        Some((row, bonus))
    }) else {
        return Ok(None);
    };

    let states = activity_state::get_in_transaction(
        tx,
        player_id,
        config_row.activity_id,
        ActivityStateKind::Act153Count,
    )
    .await?;
    let (total_count, daily_count) = decode_counts(states.get(&ACT153_ENTRY_ID), now_ms);
    let remain_total = config_row.total_limit.saturating_sub(total_count).max(0);
    let remain_daily = config_row.daily_limit.saturating_sub(daily_count).max(0);
    let used = eligible_runs.min(remain_total).min(remain_daily);
    if used <= 0 {
        return Ok(None);
    }

    let next_total = total_count.saturating_add(used);
    let next_daily = daily_count.saturating_add(used);
    let day = ServerTime::server_day(now_ms).to_string();
    activity_state::set_in_transaction(
        tx,
        player_id,
        config_row.activity_id,
        ActivityStateSet {
            kind: ActivityStateKind::Act153Count,
            entry_id: ACT153_ENTRY_ID,
            state: next_total,
            progress: next_daily,
            ext: &day,
        },
    )
    .await?;

    Ok(Some(Act153DungeonBonus {
        double_runs: used,
        extra_bonus: bonus_row.extra_bonus.clone(),
        push: Act153CountChangePush {
            activity_id: Some(config_row.activity_id),
            total_count: Some(next_total as u32),
            daily_count: Some(next_daily as u32),
        },
    }))
}

fn decode_counts(entry: Option<&(i32, i32, String)>, now_ms: i64) -> (i32, i32) {
    let Some((total, daily, stored_day)) = entry else {
        return (0, 0);
    };
    let current_day = ServerTime::server_day(now_ms).to_string();
    let daily = if stored_day == &current_day {
        (*daily).max(0)
    } else {
        0
    };
    ((*total).max(0), daily)
}

fn active_act153_activity_id_at(now_ms: i64) -> Option<i32> {
    let now_u64 = u64::try_from(now_ms).ok()?;
    config::configs::get()
        .activity153
        .iter()
        .map(|row| row.activity_id)
        .filter(|activity_id| catalog::is_activity_online_at(*activity_id, now_u64))
        .max()
}

fn latest_act153_activity_id() -> i32 {
    config::configs::get()
        .activity153
        .iter()
        .map(|row| row.activity_id)
        .max()
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

    #[tokio::test]
    async fn act153_tracks_daily_and_total_limits_only_inside_active_window() {
        let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data_dir);
        crate::init_test_server_config();

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        database::run_migrations(&pool).await.unwrap();
        let user_id = 6153;
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at)
             VALUES (?, 'act153', 0, 0)",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();

        let schedule = crate::activity::schedule::get(14008).unwrap();
        let before_start = schedule.start_time as i64 - 1_000;
        let day1 = schedule.start_time as i64 + 60_000;
        let day2 = day1 + 86_400_000;

        let mut tx = pool.begin().await.unwrap();
        assert!(
            consume_act153_in_transaction(&mut tx, user_id, 60107, 2, before_start)
                .await
                .unwrap()
                .is_none()
        );
        let first = consume_act153_in_transaction(&mut tx, user_id, 60107, 3, day1)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(first.double_runs, 3);
        assert_eq!(first.push.activity_id, Some(14008));
        assert_eq!(first.push.daily_count, Some(3));
        assert_eq!(first.push.total_count, Some(3));

        let capped = consume_act153_in_transaction(&mut tx, user_id, 60107, 3, day1)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(capped.double_runs, 1);
        assert_eq!(capped.push.daily_count, Some(4));
        assert_eq!(capped.push.total_count, Some(4));

        assert!(
            consume_act153_in_transaction(&mut tx, user_id, 60107, 1, day1)
                .await
                .unwrap()
                .is_none()
        );
        tx.commit().await.unwrap();

        let info_day1 = act153_infos(&pool, user_id, Some(14008), day1)
            .await
            .unwrap();
        assert_eq!(info_day1.daily_count, Some(4));
        assert_eq!(info_day1.total_count, Some(4));

        let info_day2 = act153_infos(&pool, user_id, Some(14008), day2)
            .await
            .unwrap();
        assert_eq!(info_day2.daily_count, Some(0));
        assert_eq!(info_day2.total_count, Some(4));
    }
}
