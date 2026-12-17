//! SQLite pool and the embedded, reversible migrations in `migrations/`.
//!
//! Migrations are compiled into the binary with `include_str!`, so the container needs no
//! migrations folder at run time and no database is needed at compile time (no sqlx macros).
//! A test (`tests/migrations.rs`) fails if a file in `migrations/` is not listed here.

use std::path::Path;
use std::time::Duration;

use sqlx::SqlSafeStr;
use sqlx::SqlitePool;
use sqlx::migrate::{MigrateError, Migration, MigrationType, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

/// One reversible migration: version, description, up SQL, down SQL.
pub struct EmbeddedMigration {
    pub version: i64,
    pub description: &'static str,
    pub up: &'static str,
    pub down: &'static str,
}

macro_rules! migration {
    ($version:expr, $name:literal) => {
        EmbeddedMigration {
            version: $version,
            description: $name,
            up: include_str!(concat!("../../../migrations/", $name, ".up.sql")),
            down: include_str!(concat!("../../../migrations/", $name, ".down.sql")),
        }
    };
}

/// Every migration, in order. File names are `<version>_<description>.{up,down}.sql`.
pub const MIGRATIONS: &[EmbeddedMigration] = &[
    migration!(1, "0001_auth"),
    migration!(2, "0002_workplace"),
    migration!(3, "0003_records"),
    migration!(4, "0004_tax_and_snapshot"),
    migration!(5, "0005_audit_log"),
    migration!(6, "0006_contract_terms"),
    migration!(7, "0007_night_day_standard"),
    migration!(8, "0008_net_inputs"),
    migration!(9, "0009_day_marks"),
];

/// Builds the sqlx migrator from [`MIGRATIONS`].
#[must_use]
pub fn migrator() -> Migrator {
    let mut list = Vec::with_capacity(MIGRATIONS.len() * 2);
    for m in MIGRATIONS {
        list.push(Migration::new(
            m.version,
            m.description.into(),
            MigrationType::ReversibleUp,
            m.up.into_sql_str(),
            false,
        ));
        list.push(Migration::new(
            m.version,
            m.description.into(),
            MigrationType::ReversibleDown,
            m.down.into_sql_str(),
            false,
        ));
    }
    Migrator::with_migrations(list)
}

/// Opens (and creates if missing) the SQLite file with foreign keys on, WAL journal and full sync.
///
/// # Errors
/// Returns the sqlx error when the file cannot be opened.
pub async fn connect(path: &Path) -> Result<SqlitePool, sqlx::Error> {
    let options = SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Wal)
        // Money data: durability over write speed.
        .synchronous(SqliteSynchronous::Full)
        .busy_timeout(Duration::from_secs(5));
    SqlitePoolOptions::new()
        .max_connections(4)
        .connect_with(options)
        .await
}

/// Applies every pending migration.
///
/// # Errors
/// Returns the sqlx migration error; a failed migration is rolled back by its transaction.
pub async fn migrate(pool: &SqlitePool) -> Result<(), MigrateError> {
    migrator().run(pool).await
}
