use super::*;

async fn test_db() -> SqlitePool {
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    init_test_db(&db).await;
    db
}

async fn init_test_db(db: &SqlitePool) {
    crate::run_migrations(db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'weekwalk-v2-state', 0, 0)",
    )
    .execute(db)
    .await
    .unwrap();
}

fn seed(time_id: i32) -> WeekwalkV2Seed {
    WeekwalkV2Seed {
        time_id,
        start_time: 100,
        end_time: 200,
        pop_rule: true,
        layers: vec![WeekwalkV2LayerSeed {
            layer_id: 10,
            scene_id: 20,
            unlock: true,
            battles: vec![WeekwalkV2BattleSeed {
                battle_id: 30,
                element_id: 40,
                index: 1,
                visible: true,
            }],
        }],
        previous_time_id: Some(time_id - 1),
        previous_layer_ids: vec![9],
    }
}

#[tokio::test]
async fn same_season_read_never_repairs_by_deleting_progress() {
    let db = test_db().await;
    let seed = seed(1);
    ensure_weekwalk_v2_state(&db, 1, &seed).await.unwrap();
    sqlx::query(
        "UPDATE user_weekwalk_v2_layers SET finished = 1, show_finished = 1
         WHERE user_id = 1 AND layer_id = 10",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "DELETE FROM user_weekwalk_v2_battles
         WHERE user_id = 1 AND layer_id = 10 AND battle_id = 30",
    )
    .execute(&db)
    .await
    .unwrap();

    ensure_weekwalk_v2_state(&db, 1, &seed).await.unwrap();

    let progress: (bool, bool) = sqlx::query_as(
        "SELECT finished, show_finished FROM user_weekwalk_v2_layers
         WHERE user_id = 1 AND layer_id = 10",
    )
    .fetch_one(&db)
    .await
    .unwrap();
    assert_eq!(progress, (true, true));
    let battle_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_weekwalk_v2_battles WHERE user_id = 1")
            .fetch_one(&db)
            .await
            .unwrap();
    assert_eq!(battle_count, 0);
}

#[tokio::test]
async fn failed_rollover_preserves_progress_and_can_be_retried() {
    let path =
        std::env::temp_dir().join(format!("enigma-weekwalk-{}.sqlite", rand::random::<u64>()));
    let options = sqlx::sqlite::SqliteConnectOptions::new()
        .filename(&path)
        .create_if_missing(true);
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .min_connections(2)
        .max_connections(2)
        .connect_with(options)
        .await
        .unwrap();
    init_test_db(&db).await;
    let old = seed(1);
    assert!(ensure_weekwalk_v2_state(&db, 1, &old).await.unwrap());
    let mut next = seed(2);
    next.previous_layer_ids = vec![10];

    sqlx::query(
        "UPDATE user_weekwalk_v2_battles SET status = 1 WHERE user_id = 1 AND battle_id = 30",
    )
    .execute(&db)
    .await
    .unwrap();
    let original = get_weekwalk_v2_info(&db, 1).await.unwrap();

    sqlx::query(
        "CREATE TRIGGER reject_settlement BEFORE INSERT ON user_weekwalk_v2_prev_settle
         BEGIN SELECT RAISE(ABORT, 'test settlement failure'); END",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(ensure_weekwalk_v2_state(&db, 1, &next).await.is_err());
    assert_eq!(get_weekwalk_v2_info(&db, 1).await.unwrap(), original);

    sqlx::query("DROP TRIGGER reject_settlement")
        .execute(&db)
        .await
        .unwrap();
    let (first, second) = tokio::join!(
        ensure_weekwalk_v2_state(&db, 1, &next),
        ensure_weekwalk_v2_state(&db, 1, &next),
    );
    assert!(first.unwrap());
    assert!(second.unwrap());
    assert!(!ensure_weekwalk_v2_state(&db, 1, &old).await.unwrap());
    let info = get_weekwalk_v2_info(&db, 1).await.unwrap();
    assert_eq!(info.time_id, Some(2));
    assert_eq!(info.layer_infos.len(), 1);
    let previous = info.prev_settle.unwrap();
    assert_eq!(previous.max_battle_id, Some(30));
    assert_eq!(previous.layer_infos.len(), 1);

    db.close().await;
    std::fs::remove_file(path).unwrap();
}
