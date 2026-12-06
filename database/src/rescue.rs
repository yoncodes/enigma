use std::{
    fs, io,
    path::{Path, PathBuf},
};

use anyhow::Context;
use sqlx::{
    Connection, SqliteConnection, SqlitePool, migrate::MigrateError, sqlite::SqliteConnectOptions,
};

use super::{
    DatabaseSettings, MIGRATIONS, connect_to, dump_all_tables, ensure_database_exists,
    restore_all_tables,
};

pub async fn migrate_or_rescue(settings: &DatabaseSettings) -> anyhow::Result<SqlitePool> {
    let path = Path::new(&settings.db_name);
    let _lock = lock_schema(PathBuf::from(format!("{}.rescue.lock", settings.db_name))).await?;
    ensure_database_exists(&settings.db_name)?;

    let mut original =
        SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(path)).await?;
    match MIGRATIONS.run(&mut original).await {
        Ok(()) => {
            original.close().await?;
            return Ok(connect_to(settings).await?);
        }
        Err(MigrateError::VersionMismatch(version)) => {
            tracing::warn!(
                version,
                "Migration checksum mismatch; starting database rescue"
            );
        }
        Err(MigrateError::VersionMissing(version)) => {
            tracing::warn!(
                version,
                "Migration version missing; starting database rescue"
            );
        }
        Err(error) => return Err(error.into()),
    }
    let rows = dump_all_tables(&mut original).await;
    let closed = original.close().await;
    let rows = rows?;
    closed?;

    let parent = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let staging = tempfile::tempdir_in(parent).context("Creating the database rescue directory")?;
    let replacement_path = staging.path().join("replacement.db");
    let mut replacement = SqliteConnection::connect_with(
        &SqliteConnectOptions::new()
            .filename(&replacement_path)
            .create_if_missing(true),
    )
    .await?;
    let restored = async {
        MIGRATIONS.run(&mut replacement).await?;
        restore_all_tables(&mut replacement, rows).await
    }
    .await;
    let closed = replacement.close().await;
    restored?;
    closed?;

    let backup_path = staging.path().join("original.db");
    fs::copy(path, &backup_path).context("Copying the original database")?;
    fs::OpenOptions::new()
        .write(true)
        .open(&backup_path)?
        .sync_all()?;
    fs::rename(backup_path, format!("{}.bak", settings.db_name))
        .context("Saving the database backup")?;
    fs::rename(&replacement_path, path).context("Promoting the rescued database")?;

    tracing::info!("DB rescue complete");
    Ok(connect_to(settings).await?)
}

async fn lock_schema(path: PathBuf) -> anyhow::Result<fs::File> {
    tokio::task::spawn_blocking(move || -> io::Result<fs::File> {
        if let Some(parent) = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
        {
            fs::create_dir_all(parent)?;
        }
        let lock = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(path)?;
        lock.lock()?;
        Ok(lock)
    })
    .await?
    .context("Acquiring the database rescue lock")
}
