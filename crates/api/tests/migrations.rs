//! T1.2: migrations apply and roll back cleanly on a temporary SQLite file.

mod common;

use std::collections::BTreeSet;
use std::path::PathBuf;

use common::TempDb;
use shift_api::db::{self, MIGRATIONS};
use sqlx::{Row, SqlitePool};

const EXPECTED_TABLES: &[&str] = &[
    "audit_log",
    "bonus",
    "day_mark",
    "leave_entitlement",
    "leave_entry",
    "month_snapshot",
    "month_snapshot_pdf",
    "pay_rule",
    "payslip_actual",
    "rate_history",
    "session",
    "shift",
    "tax_parameters",
    "tax_profile",
    "travel_history",
    "user",
    "workplace",
];

/// Every schema object except SQLite internals and sqlx's bookkeeping table, as
/// (type, name, sql) so two schemas can be compared exactly.
async fn schema(pool: &SqlitePool) -> Vec<(String, String, Option<String>)> {
    sqlx::query(
        "SELECT type, name, sql FROM sqlite_schema \
         WHERE name NOT LIKE 'sqlite_%' AND name NOT LIKE '_sqlx_migrations%' \
         ORDER BY type, name",
    )
    .fetch_all(pool)
    .await
    .unwrap()
    .into_iter()
    .map(|r| (r.get(0), r.get(1), r.get(2)))
    .collect()
}

async fn names_of(pool: &SqlitePool, kind: &str) -> BTreeSet<String> {
    schema(pool)
        .await
        .into_iter()
        .filter(|(t, _, _)| t == kind)
        .map(|(_, n, _)| n)
        .collect()
}

async fn applied_versions(pool: &SqlitePool) -> Vec<i64> {
    sqlx::query_scalar("SELECT version FROM _sqlx_migrations ORDER BY version")
        .fetch_all(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn all_migrations_apply_and_create_the_expected_schema() {
    let db = TempDb::new();
    let pool = db.migrated().await;

    let tables = names_of(&pool, "table").await;
    let expected: BTreeSet<String> = EXPECTED_TABLES.iter().map(|s| (*s).to_owned()).collect();
    assert_eq!(tables, expected);

    let triggers = names_of(&pool, "trigger").await;
    for t in [
        "audit_log_no_delete",
        "audit_log_no_update",
        "month_snapshot_no_delete",
        "month_snapshot_no_update",
        "month_snapshot_pdf_no_delete",
        "month_snapshot_pdf_no_update",
        "month_snapshot_revision_chain",
        "tax_parameters_no_update",
    ] {
        assert!(triggers.contains(t), "missing trigger {t}");
    }
    assert!(names_of(&pool, "index").await.contains("shift_one_open"));
    assert!(
        names_of(&pool, "view")
            .await
            .contains("month_snapshot_current")
    );

    let versions = applied_versions(&pool).await;
    assert_eq!(
        versions,
        MIGRATIONS.iter().map(|m| m.version).collect::<Vec<_>>()
    );

    // Running again is a no-op.
    db::migrate(&pool).await.unwrap();
    assert_eq!(applied_versions(&pool).await, versions);
}

#[tokio::test]
async fn all_migrations_roll_back_to_an_empty_schema_and_reapply() {
    let db = TempDb::new();
    let pool = db.migrated().await;
    let full = schema(&pool).await;

    db::migrator().undo(&pool, 0).await.unwrap();
    assert!(
        schema(&pool).await.is_empty(),
        "objects left after full rollback"
    );
    assert_eq!(applied_versions(&pool).await, Vec::<i64>::new());

    db::migrate(&pool).await.unwrap();
    assert_eq!(schema(&pool).await, full, "re-applied schema differs");
}

/// Each down migration restores exactly the schema that existed before its up migration.
#[tokio::test]
async fn each_down_migration_exactly_reverses_its_up_migration() {
    // Reference schema after each prefix of migrations, built forwards on a fresh file.
    let reference_db = TempDb::new();
    let reference_pool = reference_db.connect().await;
    let migrator = db::migrator();
    let mut expected = vec![schema(&reference_pool).await];
    for m in MIGRATIONS {
        migrator.run_to(m.version, &reference_pool).await.unwrap();
        expected.push(schema(&reference_pool).await);
    }

    // Roll back one version at a time on a fully migrated file and compare.
    let db = TempDb::new();
    let pool = db.migrated().await;
    for (i, m) in MIGRATIONS.iter().enumerate().rev() {
        assert_eq!(
            schema(&pool).await,
            expected[i + 1],
            "before undoing {}",
            m.description
        );
        let target = if i == 0 { 0 } else { MIGRATIONS[i - 1].version };
        migrator.undo(&pool, target).await.unwrap();
        assert_eq!(
            schema(&pool).await,
            expected[i],
            "after undoing {}",
            m.description
        );
    }
}

/// 0008 copies each workplace's monthly travel amount into the travel history from its start
/// date, and its rollback keeps the workplace rows.
#[tokio::test]
async fn migration_0008_backfills_the_travel_history() {
    let db = TempDb::new();
    let pool = db.connect().await;
    let migrator = db::migrator();
    migrator.run_to(7, &pool).await.unwrap();
    sqlx::query(
        "INSERT INTO workplace (id, name, colour, schedule_type, week_days, start_date, \
         ni_enabled, health_enabled, travel_enabled, travel_monthly_amount_agorot) VALUES \
         (1, 'A', '#112233', 'shift_based', 6, '2025-03-01', 1, 1, 1, 22500), \
         (2, 'B', '#112233', 'shift_based', 6, '2025-04-01', 1, 1, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    migrator.run_to(8, &pool).await.unwrap();
    let rows: Vec<(i64, String, i64)> = sqlx::query_as(
        "SELECT workplace_id, effective_from, monthly_amount_agorot FROM travel_history",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(rows, vec![(1, "2025-03-01".to_owned(), 22_500)]);
    migrator.undo(&pool, 7).await.unwrap();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM workplace")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(n, 2);
}

/// Rollback must also work with data present, including immutable snapshot and audit rows
/// (DROP TABLE does not fire the immutability triggers).
#[tokio::test]
async fn rollback_succeeds_with_data_in_every_immutable_table() {
    let db = TempDb::new();
    let pool = db.migrated().await;

    sqlx::query(
        "INSERT INTO workplace (id, name, colour, schedule_type, week_days, start_date, \
         ni_enabled, health_enabled, travel_enabled) \
         VALUES (1, 'A', '#112233', 'shift_based', 6, '2025-01-01', 1, 1, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO tax_parameters (id, year, version, effective_from, params_json, source_urls_json) \
         VALUES (1, 2026, '2026.2', '2026-01-01', '{}', '[]')",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO month_snapshot (id, month, workplace_id, revision, worked_minutes, gross_agorot, \
         travel_agorot, bonus_agorot, income_tax_agorot, ni_agorot, health_agorot, net_agorot, \
         detail_json, tax_parameters_id) \
         VALUES (1, '2026-01', 1, 1, 600, 100000, 0, 0, 0, 0, 0, 100000, '{}', 1)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO month_snapshot_pdf (snapshot_id, pdf_blob, sha256) VALUES (1, x'25504446', zeroblob(32))",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO audit_log (entity, action) VALUES ('workplace', 'create')")
        .execute(&pool)
        .await
        .unwrap();

    db::migrator().undo(&pool, 0).await.unwrap();
    assert_eq!(schema(&pool).await, Vec::new());
}

#[tokio::test]
async fn every_table_is_strict_and_has_no_floating_point_column() {
    let db = TempDb::new();
    let pool = db.migrated().await;

    for table in EXPECTED_TABLES {
        let strict: i64 =
            sqlx::query_scalar("SELECT strict FROM pragma_table_list WHERE name = ?1")
                .bind(table)
                .fetch_one(&pool)
                .await
                .unwrap();
        assert_eq!(strict, 1, "table {table} is not STRICT");

        let types: Vec<String> =
            sqlx::query_scalar("SELECT upper(type) FROM pragma_table_info(?1)")
                .bind(table)
                .fetch_all(&pool)
                .await
                .unwrap();
        assert_ne!(types, Vec::<String>::new(), "table {table} has no columns");
        for t in &types {
            assert!(
                matches!(t.as_str(), "INTEGER" | "TEXT" | "BLOB"),
                "table {table} has a column of type {t}"
            );
        }
    }
}

#[tokio::test]
async fn connection_settings_and_sqlite_version() {
    let db = TempDb::new();
    let pool = db.migrated().await;

    let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(fk, 1);
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(mode.to_ascii_lowercase(), "wal");

    // RUSTSEC-2026-0459 is fixed in SQLite 3.54.0; STRICT and unixepoch() need >= 3.38.
    let version: String = sqlx::query_scalar("SELECT sqlite_version()")
        .fetch_one(&pool)
        .await
        .unwrap();
    let parts: Vec<u32> = version.split('.').map(|p| p.parse().unwrap()).collect();
    assert!(
        (parts[0], parts[1]) >= (3, 54),
        "bundled SQLite {version} is older than 3.54"
    );
}

/// Every file in migrations/ is embedded, with a matching up and down file.
#[test]
fn embedded_migrations_match_the_migrations_folder() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../migrations");
    let mut ups = BTreeSet::new();
    let mut downs = BTreeSet::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if let Some(stem) = name.strip_suffix(".up.sql") {
            ups.insert(stem.to_owned());
        } else if let Some(stem) = name.strip_suffix(".down.sql") {
            downs.insert(stem.to_owned());
        } else {
            panic!("unexpected file in migrations/: {name}");
        }
    }
    assert_eq!(ups, downs, "every up migration needs a down migration");

    let embedded: BTreeSet<String> = MIGRATIONS
        .iter()
        .map(|m| m.description.to_owned())
        .collect();
    assert_eq!(ups, embedded, "migrations/ and db::MIGRATIONS differ");

    for m in MIGRATIONS {
        let prefix: i64 = m.description.split('_').next().unwrap().parse().unwrap();
        assert_eq!(
            prefix, m.version,
            "file prefix and version differ for {}",
            m.description
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("{}.up.sql", m.description))).unwrap(),
            m.up
        );
        assert_eq!(
            std::fs::read_to_string(dir.join(format!("{}.down.sql", m.description))).unwrap(),
            m.down
        );
    }
    assert!(
        MIGRATIONS.windows(2).all(|w| w[0].version < w[1].version),
        "versions must be strictly increasing"
    );
}
