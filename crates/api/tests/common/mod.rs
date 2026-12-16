//! Shared helpers for integration tests: a temporary SQLite file removed on drop.

#![allow(dead_code)] // each test binary uses a different subset

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use sqlx::SqlitePool;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A database file in the system temp folder, unique per test; the file and its WAL/SHM
/// companions are deleted when the value is dropped.
pub struct TempDb {
    path: PathBuf,
}

impl TempDb {
    #[must_use]
    pub fn new() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "shift-api-test-{}-{nanos}-{n}.sqlite3",
            std::process::id()
        ));
        Self { path }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Opens the pool exactly as the binary does (foreign keys on, WAL).
    pub async fn connect(&self) -> SqlitePool {
        shift_api::db::connect(&self.path)
            .await
            .expect("open temp db")
    }

    /// Opens the pool and applies every migration.
    pub async fn migrated(&self) -> SqlitePool {
        let pool = self.connect().await;
        shift_api::db::migrate(&pool).await.expect("migrate");
        pool
    }
}

impl Drop for TempDb {
    fn drop(&mut self) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut p = self.path.clone().into_os_string();
            p.push(suffix);
            let _ = std::fs::remove_file(PathBuf::from(p));
        }
    }
}

/// Asserts that `result` is a database error whose message contains `needle`.
#[track_caller]
pub fn assert_db_error<T: std::fmt::Debug>(result: Result<T, sqlx::Error>, needle: &str) {
    match result {
        Err(sqlx::Error::Database(e)) => assert!(
            e.message().contains(needle),
            "expected an error containing {needle:?}, got {:?}",
            e.message()
        ),
        other => panic!("expected a database error containing {needle:?}, got {other:?}"),
    }
}
