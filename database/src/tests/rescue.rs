use super::*;

#[tokio::test]
async fn concurrent_startups_rescue_once_and_keep_the_backup() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sonetto.db");
    let settings = DatabaseSettings {
        db_name: path.to_string_lossy().into_owned(),
    };
    let pool = connect_to(&settings).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (7, 'rescued', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00' WHERE version = (SELECT MIN(version) FROM _sqlx_migrations)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let original = std::fs::read(&path).unwrap();

    let (first, second) = tokio::join!(migrate_or_rescue(&settings), migrate_or_rescue(&settings));
    for pool in [first.unwrap(), second.unwrap()] {
        run_migrations(&pool).await.unwrap();
        assert_eq!(
            sqlx::query_scalar::<_, String>("SELECT username FROM users WHERE id = 7")
                .fetch_one(&pool)
                .await
                .unwrap(),
            "rescued"
        );
        pool.close().await;
    }

    let backup_path = format!("{}.bak", settings.db_name);
    assert_eq!(std::fs::read(&backup_path).unwrap(), original);
    let backup = connect_to(&DatabaseSettings {
        db_name: backup_path,
    })
    .await
    .unwrap();
    assert!(matches!(
        run_migrations(&backup).await,
        Err(migrate::MigrateError::VersionMismatch(_))
    ));
    backup.close().await;
    assert_staging_removed(dir.path());
}

#[cfg(windows)]
#[tokio::test]
async fn denied_promotion_keeps_the_original_database_in_place() {
    use std::os::windows::fs::OpenOptionsExt;

    const SHARE_READ_AND_WRITE: u32 = 0x3;

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sonetto.db");
    let settings = DatabaseSettings {
        db_name: path.to_string_lossy().into_owned(),
    };
    let pool = connect_to(&settings).await.unwrap();
    run_migrations(&pool).await.unwrap();
    sqlx::query("UPDATE _sqlx_migrations SET checksum = X'00' WHERE version = (SELECT MIN(version) FROM _sqlx_migrations)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;

    let original = std::fs::read(&path).unwrap();
    let handle = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .open(&path)
        .unwrap();
    let error = migrate_or_rescue(&settings).await.unwrap_err();
    assert_eq!(error.to_string(), "Promoting the rescued database");
    drop(handle);
    assert_eq!(std::fs::read(&path).unwrap(), original);
    assert_eq!(
        std::fs::read(format!("{}.bak", settings.db_name)).unwrap(),
        original
    );
    assert_staging_removed(dir.path());
}

#[tokio::test]
async fn startup_waits_for_the_schema_lock_before_opening_the_database() {
    use std::{
        future::{Future, poll_fn},
        task::Poll,
    };

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sonetto.db");
    let settings = DatabaseSettings {
        db_name: path.to_string_lossy().into_owned(),
    };
    let lock = std::fs::File::create(format!("{}.rescue.lock", settings.db_name)).unwrap();
    lock.lock().unwrap();

    let mut startup = std::pin::pin!(migrate_or_rescue(&settings));
    let first_poll = poll_fn(|cx| Poll::Ready(startup.as_mut().poll(cx))).await;
    assert!(first_poll.is_pending());
    assert!(!path.exists());
    assert!(!Path::new(&format!("{}.bak", settings.db_name)).exists());

    drop(lock);
    let pool = startup.await.unwrap();
    run_migrations(&pool).await.unwrap();
    pool.close().await;
    assert!(path.is_file());
    assert_staging_removed(dir.path());
}

fn assert_staging_removed(path: &Path) {
    assert!(
        std::fs::read_dir(path)
            .unwrap()
            .all(|entry| { entry.unwrap().file_type().is_ok_and(|kind| !kind.is_dir()) })
    );
}
