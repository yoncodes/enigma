use super::*;
use config::activity245::Activity245;
use config::activity245_turntable::Activity245Turntable;
use rand::Rng;
use sonettobuf::{Act245GetInfoReply, Act245SummonReply, Act245SummonedInfo};

const INIT_ENTRY_ID: i32 = 0;

pub struct Act245InfoResult {
    pub reply: Act245GetInfoReply,
    pub rewards: Option<reward::AppliedRewards>,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub struct Act245SummonResult {
    pub reply: Act245SummonReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

fn activity_config(
    activity_id: i32,
) -> Result<(&'static Activity245, Vec<&'static Activity245Turntable>), AppError> {
    let tables = config::configs::get();
    let cfg = tables
        .activity245
        .iter()
        .find(|row| row.activity_id == activity_id)
        .ok_or(AppError::InvalidRequest)?;
    let mut pool = tables
        .activity245_turntable
        .iter()
        .filter(|row| row.activity_id == activity_id)
        .collect::<Vec<_>>();
    pool.sort_by_key(|row| row.id);
    if pool.is_empty() {
        return Err(AppError::InvalidRequest);
    }
    Ok((cfg, pool))
}

pub async fn act245_info(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
) -> Result<Act245InfoResult, AppError> {
    let server_day = common::time::ServerTime::server_day(common::time::ServerTime::now_ms());
    act245_info_at(db, player_id, activity_id, server_day).await
}

pub(crate) async fn sync_login_tickets(
    db: &SqlitePool,
    player_id: i64,
    activity_ids: &[i32],
    server_day: i64,
) -> Result<Vec<reward::AppliedRewards>, AppError> {
    let mut granted = Vec::new();
    for &activity_id in activity_ids {
        let Ok((cfg, _)) = activity_config(activity_id) else {
            continue;
        };
        let mut tx = db.begin().await?;
        let (rewards, _) = grant_daily_tickets_in_transaction(
            &mut tx,
            db,
            player_id,
            activity_id,
            cfg,
            server_day,
        )
        .await?;
        tx.commit().await?;
        if let Some(rewards) = rewards {
            granted.push(rewards);
        }
    }
    Ok(granted)
}

async fn act245_info_at(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    server_day: i64,
) -> Result<Act245InfoResult, AppError> {
    let (cfg, _) = activity_config(activity_id)?;
    let mut tx = db.begin().await?;
    let (rewards, material_changes) =
        grant_daily_tickets_in_transaction(&mut tx, db, player_id, activity_id, cfg, server_day)
            .await?;

    let states = activity_state::get_in_transaction(
        &mut tx,
        player_id,
        activity_id,
        ActivityStateKind::Act245Summon,
    )
    .await?;
    tx.commit().await?;

    let mut summoned_infos = states
        .into_iter()
        .filter_map(|(reward_id, (_, count, _))| {
            (count > 0).then_some(Act245SummonedInfo {
                reward_id: Some(reward_id),
                summoned_count: Some(count),
            })
        })
        .collect::<Vec<_>>();
    summoned_infos.sort_by_key(|entry| entry.reward_id.unwrap_or_default());

    Ok(Act245InfoResult {
        reply: Act245GetInfoReply {
            activity_id: Some(activity_id),
            summoned_infos,
        },
        rewards,
        material_changes,
    })
}

async fn grant_daily_tickets_in_transaction(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    cfg: &Activity245,
    server_day: i64,
) -> Result<(Option<reward::AppliedRewards>, Vec<(u32, u32, i32)>), AppError> {
    if cfg.ticket_id <= 0 {
        return Ok((None, Vec::new()));
    }
    let today = i32::try_from(server_day).unwrap_or(i32::MAX);
    let existing = sqlx::query_as::<_, (i32, i32, i64)>(
        "SELECT state, progress, updated_at
         FROM user_activity_state
         WHERE user_id = ? AND activity_id = ? AND kind = ? AND entry_id = ?",
    )
    .bind(player_id)
    .bind(activity_id)
    .bind(ActivityStateKind::Act245Init.id())
    .bind(INIT_ENTRY_ID)
    .fetch_optional(&mut **tx)
    .await?;

    let login_extra_days = if cfg.login_activity_id > 0 {
        let login_count: i32 = sqlx::query_scalar(
            "SELECT progress
             FROM user_activity_state
             WHERE user_id = ? AND activity_id = ? AND kind = ? AND entry_id = 0",
        )
        .bind(player_id)
        .bind(cfg.login_activity_id)
        .bind(ActivityStateKind::Act101LoginProgress.id())
        .fetch_optional(&mut **tx)
        .await?
        .unwrap_or_default();
        (login_count - 1).max(0)
    } else {
        0
    };

    let (grant, new_total) = match existing {
        None => {
            let initial = cfg
                .first_ticket
                .max(0)
                .saturating_add(cfg.daily_ticket.max(0).saturating_mul(login_extra_days));
            let grant = if cfg.ticket_limit > 0 {
                initial.min(cfg.ticket_limit)
            } else {
                initial
            };
            (grant, grant)
        }
        Some((last_day, stored_total, updated_at)) => {
            if last_day <= 1 && stored_total == 0 {
                // Migrate legacy rows that stored (state=1, progress=0) after granting first_ticket,
                // backfilling any daily tickets missed since their initial Act245Init timestamp.
                let effective_total = cfg.first_ticket.max(0);
                let first_day = if updated_at > 0 {
                    i32::try_from(common::time::ServerTime::server_day(updated_at)).unwrap_or(today)
                } else {
                    super::schedule::get(activity_id)
                        .and_then(|s| i64::try_from(s.start_time).ok())
                        .and_then(|ms| i32::try_from(common::time::ServerTime::server_day(ms)).ok())
                        .unwrap_or(today.saturating_sub(1))
                };
                let missed_days = (today - first_day).max(login_extra_days).max(1);
                let remaining = if cfg.ticket_limit > 0 {
                    (cfg.ticket_limit - effective_total).max(0)
                } else {
                    i32::MAX
                };
                let grant = cfg
                    .daily_ticket
                    .max(0)
                    .saturating_mul(missed_days)
                    .min(remaining);
                (grant, effective_total.saturating_add(grant))
            } else {
                let effective_total = stored_total.max(0);
                if today <= last_day {
                    return Ok((None, Vec::new()));
                }
                let remaining = if cfg.ticket_limit > 0 {
                    (cfg.ticket_limit - effective_total).max(0)
                } else {
                    i32::MAX
                };
                let grant = cfg.daily_ticket.max(0).min(remaining);
                (grant, effective_total.saturating_add(grant))
            }
        }
    };

    activity_state::set_in_transaction(
        tx,
        player_id,
        activity_id,
        ActivityStateSet {
            kind: ActivityStateKind::Act245Init,
            entry_id: INIT_ENTRY_ID,
            state: today,
            progress: new_total,
            ext: "",
        },
    )
    .await?;

    if grant <= 0 {
        return Ok((None, Vec::new()));
    }

    let reward_set = reward::RewardSet {
        currencies: vec![(cfg.ticket_id, grant)],
        ..Default::default()
    };
    let changes = reward_set.material_changes();
    let applied = reward::apply_in_transaction(tx, db, player_id, reward_set).await?;
    Ok((Some(applied), changes))
}

pub async fn act245_summon(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    count: i32,
) -> Result<Act245SummonResult, AppError> {
    act245_summon_with_picker(db, player_id, activity_id, count, |total_weight| {
        rand::rng().random_range(0..total_weight)
    })
    .await
}

async fn act245_summon_with_picker<F>(
    db: &SqlitePool,
    player_id: i64,
    activity_id: i32,
    count: i32,
    mut pick_weight: F,
) -> Result<Act245SummonResult, AppError>
where
    F: FnMut(i64) -> i64,
{
    if count <= 0 {
        return Err(AppError::InvalidRequest);
    }
    let (cfg, pool_rows) = activity_config(activity_id)?;
    if cfg.cost <= 0 || cfg.ticket_id <= 0 {
        return Err(AppError::InvalidRequest);
    }
    let total_cost = cfg
        .cost
        .checked_mul(count)
        .ok_or(AppError::InvalidRequest)?;

    let mut tx = db.begin().await?;
    let existing = activity_state::get_in_transaction(
        &mut tx,
        player_id,
        activity_id,
        ActivityStateKind::Act245Summon,
    )
    .await?;

    struct PoolEntry {
        row: &'static Activity245Turntable,
        summoned: i32,
        remaining: i32,
    }

    let mut entries = pool_rows
        .into_iter()
        .filter_map(|row| {
            let summoned = existing
                .get(&row.id)
                .map(|(_, progress, _)| *progress)
                .unwrap_or(0)
                .max(0);
            let remaining = (row.available_time - summoned).max(0);
            (remaining > 0).then_some(PoolEntry {
                row,
                summoned,
                remaining,
            })
        })
        .collect::<Vec<_>>();

    let total_remaining: i64 = entries.iter().map(|entry| i64::from(entry.remaining)).sum();
    if total_remaining < i64::from(count) {
        return Err(AppError::InvalidRequest);
    }

    let costs = reward::RewardSet {
        currencies: vec![(cfg.ticket_id, total_cost)],
        ..Default::default()
    };
    let consumed = reward::consume(&mut tx, player_id, &costs).await?;

    let mut reward_ids = Vec::with_capacity(count as usize);
    let mut granted_set = reward::RewardSet::default();
    let mut updated_counts = HashMap::<i32, i32>::new();

    for _ in 0..count {
        let total_weight: i64 = entries
            .iter()
            .filter(|entry| entry.remaining > 0)
            .map(|entry| i64::from(entry.row.weight.max(1)))
            .sum();
        if total_weight <= 0 {
            return Err(AppError::InvalidRequest);
        }
        let target = pick_weight(total_weight).clamp(0, total_weight - 1);
        let mut cursor = 0i64;
        let selected_idx = entries
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.remaining > 0)
            .find_map(|(idx, entry)| {
                cursor += i64::from(entry.row.weight.max(1));
                (target < cursor).then_some(idx)
            })
            .ok_or(AppError::InvalidRequest)?;

        let entry = &mut entries[selected_idx];
        entry.remaining -= 1;
        entry.summoned += 1;
        reward_ids.push(entry.row.id);
        updated_counts.insert(entry.row.id, entry.summoned);
        granted_set.extend(reward::parse(&entry.row.reward));
    }

    for (reward_id, new_count) in updated_counts {
        activity_state::set_in_transaction(
            &mut tx,
            player_id,
            activity_id,
            ActivityStateSet {
                kind: ActivityStateKind::Act245Summon,
                entry_id: reward_id,
                state: new_count,
                progress: new_count,
                ext: "",
            },
        )
        .await?;
    }

    let material_changes = granted_set.material_changes();
    let mut rewards = reward::apply_in_transaction(&mut tx, db, player_id, granted_set).await?;
    tx.commit().await?;

    rewards.item_ids.extend(consumed.item_ids);
    rewards.currency_ids.extend(consumed.currency_ids);

    Ok(Act245SummonResult {
        reply: Act245SummonReply {
            activity_id: Some(activity_id),
            reward_ids,
        },
        rewards,
        material_changes,
    })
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
             VALUES (7, 'act245-test', 0, 0)",
        )
        .execute(&db)
        .await
        .unwrap();
        db
    }

    #[tokio::test]
    async fn act245_info_grants_first_ticket_once_and_summon_respects_caps() {
        let db = test_db().await;

        let first = act245_info(&db, 7, 14021).await.unwrap();
        assert_eq!(first.reply.activity_id, Some(14021));
        assert!(first.reply.summoned_infos.is_empty());
        assert_eq!(
            first.rewards.as_ref().unwrap().currency_ids,
            vec![(4002, 5)]
        );

        let second = act245_info(&db, 7, 14021).await.unwrap();
        assert!(second.rewards.is_none());

        let summon = act245_summon_with_picker(&db, 7, 14021, 2, |_| 0)
            .await
            .unwrap();
        assert_eq!(summon.reply.activity_id, Some(14021));
        assert_eq!(summon.reply.reward_ids, vec![101, 102]);
        assert!(summon.rewards.currency_ids.contains(&(4002, -2)));

        let info_after = act245_info(&db, 7, 14021).await.unwrap();
        assert_eq!(
            info_after.reply.summoned_infos,
            vec![
                Act245SummonedInfo {
                    reward_id: Some(101),
                    summoned_count: Some(1),
                },
                Act245SummonedInfo {
                    reward_id: Some(102),
                    summoned_count: Some(1),
                },
            ]
        );

        // 3 tickets remain; requesting 4 fails atomically with InsufficientCurrency.
        assert!(matches!(
            act245_summon_with_picker(&db, 7, 14021, 4, |_| 0).await,
            Err(AppError::InsufficientCurrency)
        ));
        let qty: i32 = sqlx::query_scalar(
            "SELECT quantity FROM currencies WHERE user_id = 7 AND currency_id = 4002",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(qty, 3);
    }

    #[tokio::test]
    async fn act245_grants_daily_tickets_once_per_server_day_up_to_limit() {
        let db = test_db().await;

        // Day 100: initial 5 tickets.
        let day1 = act245_info_at(&db, 7, 14021, 100).await.unwrap();
        assert_eq!(day1.rewards.as_ref().unwrap().currency_ids, vec![(4002, 5)]);
        // Same day: no extra grant.
        assert!(
            act245_info_at(&db, 7, 14021, 100)
                .await
                .unwrap()
                .rewards
                .is_none()
        );

        // Next 11 days (days 101..=111): +1 per day -> 5 + 11 = 16 (ticket_limit).
        for day in 101..=111 {
            let res = act245_info_at(&db, 7, 14021, day).await.unwrap();
            assert_eq!(res.rewards.as_ref().unwrap().currency_ids, vec![(4002, 1)]);
        }

        // Day 112: capped at 16 total granted, no further ticket.
        assert!(
            act245_info_at(&db, 7, 14021, 112)
                .await
                .unwrap()
                .rewards
                .is_none()
        );

        let qty: i32 = sqlx::query_scalar(
            "SELECT quantity FROM currencies WHERE user_id = 7 AND currency_id = 4002",
        )
        .fetch_one(&db)
        .await
        .unwrap();
        assert_eq!(qty, 16);
    }

    #[tokio::test]
    async fn act245_migrates_legacy_init_row_and_backfills_missed_days() {
        let db = test_db().await;
        // Simulate a legacy row created 5 server days before day 20_800.
        let five_days_ago_ms = 20_795_i64 * 86_400_000 + 12 * 3_600_000;
        let expected_missed =
            (20_800 - common::time::ServerTime::server_day(five_days_ago_ms)) as i32;
        sqlx::query(
            "INSERT INTO user_activity_state
                (user_id, activity_id, kind, entry_id, state, progress, ext, updated_at)
             VALUES (7, 14021, ?, 0, 1, 0, '', ?)",
        )
        .bind(ActivityStateKind::Act245Init.id())
        .bind(five_days_ago_ms)
        .execute(&db)
        .await
        .unwrap();

        let granted = sync_login_tickets(&db, 7, &[14021], 20_800).await.unwrap();
        assert_eq!(granted.len(), 1);
        assert_eq!(granted[0].currency_ids, vec![(4002, expected_missed)]);
        assert!(
            sync_login_tickets(&db, 7, &[14021], 20_800)
                .await
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn act245_new_init_credits_prior_login_activity_days() {
        let db = test_db().await;
        for day in 20_797..=20_800 {
            activity101::record_login_progress(&db, 7, &[14025], day)
                .await
                .unwrap();
        }

        let res = act245_info_at(&db, 7, 14021, 20_800).await.unwrap();
        // 5 first_ticket + 3 extra login days on 14025 = 8 total.
        assert_eq!(res.rewards.as_ref().unwrap().currency_ids, vec![(4002, 8)]);
    }
}
