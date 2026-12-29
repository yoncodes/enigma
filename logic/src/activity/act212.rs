use super::*;
use database::db::game::charges;
use sqlx::{Sqlite, Transaction};

const ACTIVATION_ENTRY_ID: i32 = 0;

pub struct Act212Claim {
    pub reply: Act212ReceiveBonusReply,
    pub rewards: reward::AppliedRewards,
    pub material_changes: Vec<(u32, u32, i32)>,
}

pub async fn act212_info(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
) -> Result<GetAct212InfoReply, AppError> {
    act212_info_at(
        db,
        player_id,
        activity_id,
        common::time::ServerTime::now_ms(),
    )
    .await
}

async fn act212_info_at(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    now_ms: i64,
) -> Result<GetAct212InfoReply, AppError> {
    let act212_info = act212_info_no_at(db, player_id, activity_id, now_ms).await?;
    Ok(GetAct212InfoReply {
        act212_info: Some(act212_info),
    })
}

pub(crate) async fn activate_act212_for_purchase_in_transaction(
    tx: &mut Transaction<'_, Sqlite>,
    player_id: i64,
    goods_id: i32,
    now_ms: i64,
) -> Result<Option<Act212InfoNo>, AppError> {
    let Some(activity_id) = config::configs::get()
        .activity212_bonus
        .iter()
        .filter(|row| row.packs_id == goods_id)
        .map(|row| row.activity_id)
        .max()
    else {
        return Ok(None);
    };

    let purchase_day = common::time::ServerTime::server_day(now_ms) as i32;
    let end_time = now_ms + act212_duration_ms(activity_id);
    let end_time_str = end_time.to_string();
    activity_state::set_in_transaction(
        tx,
        player_id,
        activity_id,
        ActivityStateSet {
            kind: ActivityStateKind::Act212Bonus,
            entry_id: ACTIVATION_ENTRY_ID,
            state: 1,
            progress: purchase_day,
            ext: &end_time_str,
        },
    )
    .await?;

    let states = activity_state::get_in_transaction(
        tx,
        player_id,
        activity_id,
        ActivityStateKind::Act212Bonus,
    )
    .await?;
    Ok(Some(build_active_act212_info(
        activity_id,
        &states,
        i64::from(purchase_day),
        end_time,
        now_ms,
    )))
}

pub async fn receive_act212_bonus(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    id: Option<i32>,
) -> Result<Act212Claim, AppError> {
    receive_act212_bonus_at(
        db,
        player_id,
        activity_id,
        id,
        common::time::ServerTime::now_ms(),
    )
    .await
}

async fn receive_act212_bonus_at(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    id: Option<i32>,
    now_ms: i64,
) -> Result<Act212Claim, AppError> {
    let activity_id = activity_id.unwrap_or_else(latest_act212_activity_id);
    let id = id.ok_or(AppError::InvalidRequest)?;
    let row = config::configs::get()
        .activity212_bonus
        .iter()
        .find(|row| row.activity_id == activity_id && row.id == id)
        .ok_or(AppError::InvalidRequest)?;
    let info = act212_info_no_at(db, player_id, Some(activity_id), now_ms).await?;
    let claimable = info.is_active == Some(true)
        && info
            .bonuss
            .iter()
            .any(|bonus| bonus.id == Some(id) && bonus.status == Some(1));
    if !claimable {
        return Err(AppError::InvalidRequest);
    }

    activity_state::set(
        db,
        player_id,
        activity_id,
        ActivityStateSet {
            kind: ActivityStateKind::Act212Bonus,
            entry_id: id,
            state: 2,
            progress: 0,
            ext: "",
        },
    )
    .await?;

    let parsed = reward::parse(&row.bonus);
    let material_changes = parsed.material_changes();
    let rewards = reward::apply(db, player_id, parsed).await?;

    Ok(Act212Claim {
        reply: Act212ReceiveBonusReply {
            activity_id: Some(activity_id),
            id: Some(id),
            status: Some(2),
        },
        rewards,
        material_changes,
    })
}

async fn act212_info_no_at(
    db: &SqlitePool,
    player_id: i64,
    activity_id: Option<i32>,
    now_ms: i64,
) -> Result<Act212InfoNo, AppError> {
    let activity_id = activity_id.unwrap_or_else(latest_act212_activity_id);
    let mut states =
        activity_state::get(db, player_id, activity_id, ActivityStateKind::Act212Bonus).await?;

    let activation = if let Some((_, purchase_day, ext)) = states.get(&ACTIVATION_ENTRY_ID) {
        let end_time = ext
            .parse::<i64>()
            .unwrap_or_else(|_| now_ms + act212_duration_ms(activity_id));
        Some((i64::from(*purchase_day), end_time))
    } else if let Some(packs_id) = act212_packs_id(activity_id)
        && !charges::is_first_purchase(db, player_id, packs_id).await?
    {
        let purchase_day = common::time::ServerTime::server_day(now_ms) as i32;
        let end_time = now_ms + act212_duration_ms(activity_id);
        let end_time_str = end_time.to_string();
        activity_state::set(
            db,
            player_id,
            activity_id,
            ActivityStateSet {
                kind: ActivityStateKind::Act212Bonus,
                entry_id: ACTIVATION_ENTRY_ID,
                state: 1,
                progress: purchase_day,
                ext: &end_time_str,
            },
        )
        .await?;
        states.insert(ACTIVATION_ENTRY_ID, (1, purchase_day, end_time_str));
        Some((i64::from(purchase_day), end_time))
    } else {
        None
    };

    let Some((purchase_day, end_time)) = activation else {
        return Ok(Act212InfoNo {
            activity_id: Some(activity_id),
            is_active: Some(false),
            bonuss: Vec::new(),
            end_time: None,
        });
    };

    Ok(build_active_act212_info(
        activity_id,
        &states,
        purchase_day,
        end_time,
        now_ms,
    ))
}

fn build_active_act212_info(
    activity_id: i32,
    states: &std::collections::HashMap<i32, (i32, i32, String)>,
    purchase_day: i64,
    end_time: i64,
    now_ms: i64,
) -> Act212InfoNo {
    let unlocked_days = (common::time::ServerTime::server_day(now_ms) - purchase_day + 1).max(1);
    let mut bonuss = config::configs::get()
        .activity212_bonus
        .iter()
        .filter(|row| row.activity_id == activity_id)
        .map(|row| {
            let status = if states.get(&row.id).is_some_and(|(state, _, _)| *state == 2) {
                2
            } else if i64::from(row.id) <= unlocked_days {
                1
            } else {
                0
            };
            Act212BonusNo {
                id: Some(row.id),
                status: Some(status),
            }
        })
        .collect::<Vec<_>>();
    bonuss.sort_by_key(|bonus| bonus.id.unwrap_or_default());

    Act212InfoNo {
        activity_id: Some(activity_id),
        is_active: Some(true),
        bonuss,
        end_time: Some(end_time),
    }
}

fn act212_packs_id(activity_id: i32) -> Option<i32> {
    config::configs::get()
        .activity212_bonus
        .iter()
        .find(|row| row.activity_id == activity_id && row.packs_id > 0)
        .map(|row| row.packs_id)
}

fn act212_duration_ms(activity_id: i32) -> i64 {
    config::configs::get()
        .activity212_const
        .iter()
        .find(|row| row.activity_id == activity_id)
        .map(|row| i64::from(row.value) * 86_400_000)
        .unwrap_or(14 * 86_400_000)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn act212_requires_current_version_pack_and_unlocks_daily() {
        let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
        let _ = config::init(&data_dir);
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        database::run_migrations(&pool).await.unwrap();
        sqlx::query(
            "INSERT INTO users (id, username, created_at, updated_at) VALUES (212, 'act212', 0, 0)",
        )
        .execute(&pool)
        .await
        .unwrap();

        let day1_ms = 20_800_i64 * 86_400_000 + 36_000_000;
        let day2_ms = day1_ms + 86_400_000;

        // Purchasing the previous version's pack (837006 for 13721) does not activate 14005.
        charges::record_purchase(&pool, 212, 837006).await.unwrap();
        let before = act212_info_at(&pool, 212, Some(14005), day1_ms)
            .await
            .unwrap()
            .act212_info
            .unwrap();
        assert_eq!(before.is_active, Some(false));
        assert!(before.bonuss.is_empty());
        assert_eq!(before.end_time, None);

        // Purchasing 840009 activates 14005 with Day 1 claimable and Days 2..5 locked.
        let mut tx = pool.begin().await.unwrap();
        charges::record_purchase_in_transaction(&mut tx, 212, 840009)
            .await
            .unwrap();
        let pushed = activate_act212_for_purchase_in_transaction(&mut tx, 212, 840009, day1_ms)
            .await
            .unwrap()
            .unwrap();
        tx.commit().await.unwrap();
        assert_eq!(pushed.activity_id, Some(14005));
        assert_eq!(pushed.is_active, Some(true));
        assert_eq!(pushed.end_time, Some(day1_ms + 14 * 86_400_000));
        assert_eq!(
            pushed
                .bonuss
                .iter()
                .map(|b| (b.id.unwrap(), b.status.unwrap()))
                .collect::<Vec<_>>(),
            vec![(1, 1), (2, 0), (3, 0), (4, 0), (5, 0)]
        );

        // Day 1 can be claimed; Day 2 cannot yet be claimed on Day 1.
        let claim1 = receive_act212_bonus_at(&pool, 212, Some(14005), Some(1), day1_ms)
            .await
            .unwrap();
        assert_eq!(claim1.reply.status, Some(2));
        assert!(
            receive_act212_bonus_at(&pool, 212, Some(14005), Some(2), day1_ms)
                .await
                .is_err()
        );

        // On Day 2, Day 2 unlocks (status = 1) while Day 1 remains claimed (status = 2).
        let day2 = act212_info_at(&pool, 212, Some(14005), day2_ms)
            .await
            .unwrap()
            .act212_info
            .unwrap();
        assert_eq!(
            day2.bonuss
                .iter()
                .map(|b| (b.id.unwrap(), b.status.unwrap()))
                .collect::<Vec<_>>(),
            vec![(1, 2), (2, 1), (3, 0), (4, 0), (5, 0)]
        );
    }
}
