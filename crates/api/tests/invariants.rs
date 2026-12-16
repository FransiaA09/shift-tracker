//! T1.2: the four invariants and the other schema constraints are enforced by the database.
//!
//! 1. Money in integer agorot, durations in integer minutes.
//! 2. UTC instants (integer unix seconds).
//! 3. Closed snapshots are immutable; corrections are revisions.
//! 4. At most one open shift.

mod common;

use common::{TempDb, assert_db_error};
use sqlx::SqlitePool;

const SHIFT_A: &str = "0b9e4f0c-6a51-4d6e-9a3b-1f2e3d4c5b6a";
const SHIFT_B: &str = "1c8d5e1d-7b62-4e7f-8b4c-2a3b4c5d6e7f";
const SHIFT_C: &str = "2d7c6f2e-8c73-4f80-9c5d-3b4c5d6e7f80";

async fn setup() -> (TempDb, SqlitePool) {
    let db = TempDb::new();
    let pool = db.migrated().await;
    sqlx::query(
        "INSERT INTO workplace (id, name, colour, schedule_type, week_days, start_date, \
         ni_enabled, health_enabled, travel_enabled, travel_monthly_amount_agorot) \
         VALUES (1, 'Workplace A', '#1A2B3C', 'shift_based', 6, '2024-03-01', 1, 1, 1, 22600)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO tax_parameters (id, year, version, effective_from, params_json, source_urls_json) \
         VALUES (1, 2026, '2026.2', '2026-01-01', '{\"k\":1}', '[\"https://example.invalid/\"]')",
    )
    .execute(&pool)
    .await
    .unwrap();
    (db, pool)
}

async fn insert_shift(
    pool: &SqlitePool,
    id: &str,
    start: i64,
    end: Option<i64>,
) -> Result<(), sqlx::Error> {
    sqlx::query("INSERT INTO shift (id, workplace_id, start_utc, end_utc, source) VALUES (?1, 1, ?2, ?3, 'clock')")
        .bind(id)
        .bind(start)
        .bind(end)
        .execute(pool)
        .await
        .map(|_| ())
}

const INSERT_SNAPSHOT: &str = "INSERT INTO month_snapshot (id, month, workplace_id, revision, supersedes_id, \
     revision_reason, worked_minutes, gross_agorot, travel_agorot, bonus_agorot, income_tax_agorot, \
     ni_agorot, health_agorot, net_agorot, detail_json, tax_parameters_id) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, 9000, 600000, 22600, 0, 30000, 6000, 18000, 568600, '{}', 1)";

#[allow(clippy::too_many_arguments)]
async fn insert_snapshot(
    pool: &SqlitePool,
    id: i64,
    month: &str,
    workplace: Option<i64>,
    revision: i64,
    supersedes: Option<i64>,
    reason: Option<&str>,
) -> Result<(), sqlx::Error> {
    sqlx::query(INSERT_SNAPSHOT)
        .bind(id)
        .bind(month)
        .bind(workplace)
        .bind(revision)
        .bind(supersedes)
        .bind(reason)
        .execute(pool)
        .await
        .map(|_| ())
}

// ---------------------------------------------------------------- invariant 1: integer money and minutes

#[tokio::test]
async fn a_float_in_a_money_column_is_rejected() {
    let (_db, pool) = setup().await;

    assert_db_error(
        sqlx::query("INSERT INTO rate_history (workplace_id, effective_from, hourly_rate_agorot) VALUES (1, '2026-01-01', ?1)")
            .bind(4_250.5_f64)
            .execute(&pool)
            .await,
        "cannot store REAL value in INTEGER column",
    );
    assert_db_error(
        sqlx::query(
            "INSERT INTO bonus (workplace_id, month, amount_agorot) VALUES (1, '2026-01', 1000.25)",
        )
        .execute(&pool)
        .await,
        "cannot store REAL value in INTEGER column",
    );
    assert_db_error(
        sqlx::query("UPDATE workplace SET travel_monthly_amount_agorot = 0.5 WHERE id = 1")
            .execute(&pool)
            .await,
        "cannot store REAL value in INTEGER column",
    );
    // Text that is not an integer is refused too.
    assert_db_error(
        sqlx::query("INSERT INTO bonus (workplace_id, month, amount_agorot) VALUES (1, '2026-01', '12.50 ILS')")
            .execute(&pool)
            .await,
        "cannot store TEXT value in INTEGER column",
    );
    // Negative money where it makes no sense.
    assert_db_error(
        sqlx::query("INSERT INTO rate_history (workplace_id, effective_from, hourly_rate_agorot) VALUES (1, '2026-01-01', -1)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    // A whole-agorot integer is accepted.
    sqlx::query("INSERT INTO rate_history (workplace_id, effective_from, hourly_rate_agorot) VALUES (1, '2026-01-01', 4250)")
        .execute(&pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_float_in_a_snapshot_money_column_is_rejected() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query(
            "INSERT INTO month_snapshot (month, workplace_id, revision, worked_minutes, gross_agorot, \
             travel_agorot, bonus_agorot, income_tax_agorot, ni_agorot, health_agorot, net_agorot, \
             detail_json, tax_parameters_id) \
             VALUES ('2026-01', 1, 1, 600, 100000.5, 0, 0, 0, 0, 0, 100000, '{}', 1)",
        )
        .execute(&pool)
        .await,
        "cannot store REAL value in INTEGER column",
    );
}

#[tokio::test]
async fn a_float_in_a_minutes_column_is_rejected() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query("INSERT INTO shift (id, workplace_id, start_utc, end_utc, break_minutes, source) VALUES (?1, 1, 0, 3600, 7.5, 'manual')")
            .bind(SHIFT_A)
            .execute(&pool)
            .await,
        "cannot store REAL value in INTEGER column",
    );
    assert_db_error(
        sqlx::query(
            "INSERT INTO month_snapshot (month, workplace_id, revision, worked_minutes, gross_agorot, \
             travel_agorot, bonus_agorot, income_tax_agorot, ni_agorot, health_agorot, net_agorot, \
             detail_json, tax_parameters_id) \
             VALUES ('2026-01', 1, 1, 600.5, 100000, 0, 0, 0, 0, 0, 100000, '{}', 1)",
        )
        .execute(&pool)
        .await,
        "cannot store REAL value in INTEGER column",
    );
    assert_db_error(
        sqlx::query("UPDATE workplace SET daily_standard_minutes = 480.5 WHERE id = 1")
            .execute(&pool)
            .await,
        "cannot store REAL value in INTEGER column",
    );
}

#[tokio::test]
async fn a_break_cannot_exceed_the_shift() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query("INSERT INTO shift (id, workplace_id, start_utc, end_utc, break_minutes, source) VALUES (?1, 1, 0, 3600, 61, 'manual')")
            .bind(SHIFT_A)
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    sqlx::query("INSERT INTO shift (id, workplace_id, start_utc, end_utc, break_minutes, source) VALUES (?1, 1, 0, 3600, 60, 'manual')")
        .bind(SHIFT_A)
        .execute(&pool)
        .await
        .unwrap();
}

// ---------------------------------------------------------------- invariant 2: UTC instants

#[tokio::test]
async fn instants_must_be_integer_unix_seconds() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query("INSERT INTO shift (id, workplace_id, start_utc, source) VALUES (?1, 1, '2026-03-27T08:00:00+03:00', 'clock')")
            .bind(SHIFT_A)
            .execute(&pool)
            .await,
        "cannot store TEXT value in INTEGER column",
    );
    assert_db_error(
        sqlx::query("INSERT INTO shift (id, workplace_id, start_utc, source) VALUES (?1, 1, 1774591200.5, 'clock')")
            .bind(SHIFT_A)
            .execute(&pool)
            .await,
        "cannot store REAL value in INTEGER column",
    );
    assert_db_error(
        insert_shift(&pool, SHIFT_A, -1, None).await,
        "CHECK constraint failed",
    );
    // End must be after start.
    assert_db_error(
        insert_shift(&pool, SHIFT_A, 1_774_591_200, Some(1_774_591_200)).await,
        "CHECK constraint failed",
    );
    insert_shift(&pool, SHIFT_A, 1_774_591_200, Some(1_774_620_000))
        .await
        .unwrap();
}

#[tokio::test]
async fn calendar_dates_and_months_are_validated() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query("INSERT INTO rate_history (workplace_id, effective_from, hourly_rate_agorot) VALUES (1, '2026-02-30', 4000)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    assert_db_error(
        sqlx::query("INSERT INTO rate_history (workplace_id, effective_from, hourly_rate_agorot) VALUES (1, 'yesterday', 4000)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    assert_db_error(
        sqlx::query(
            "INSERT INTO bonus (workplace_id, month, amount_agorot) VALUES (1, '2026-13', 100)",
        )
        .execute(&pool)
        .await,
        "CHECK constraint failed",
    );
    assert_db_error(
        sqlx::query("INSERT INTO bonus (workplace_id, month, paid_on, amount_agorot) VALUES (1, '2026-01', '2026-02-01', 100)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
}

// ---------------------------------------------------------------- invariant 3: immutable snapshots, revisions

#[tokio::test]
async fn updating_or_deleting_a_snapshot_fails() {
    let (_db, pool) = setup().await;
    insert_snapshot(&pool, 1, "2026-01", Some(1), 1, None, None)
        .await
        .unwrap();

    assert_db_error(
        sqlx::query("UPDATE month_snapshot SET gross_agorot = 1 WHERE id = 1")
            .execute(&pool)
            .await,
        "month_snapshot rows are immutable",
    );
    assert_db_error(
        sqlx::query("DELETE FROM month_snapshot WHERE id = 1")
            .execute(&pool)
            .await,
        "month_snapshot rows are immutable",
    );
    let gross: i64 = sqlx::query_scalar("SELECT gross_agorot FROM month_snapshot WHERE id = 1")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(gross, 600_000);
}

#[tokio::test]
async fn a_revision_row_succeeds_and_keeps_the_old_row() {
    let (_db, pool) = setup().await;
    insert_snapshot(&pool, 1, "2026-01", Some(1), 1, None, None)
        .await
        .unwrap();
    insert_snapshot(
        &pool,
        2,
        "2026-01",
        Some(1),
        2,
        Some(1),
        Some("rate correction"),
    )
    .await
    .unwrap();
    insert_snapshot(
        &pool,
        3,
        "2026-01",
        Some(1),
        3,
        Some(2),
        Some("second correction"),
    )
    .await
    .unwrap();

    let all: i64 =
        sqlx::query_scalar("SELECT count(*) FROM month_snapshot WHERE month = '2026-01'")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(all, 3, "old revisions are kept");

    let current: Vec<i64> =
        sqlx::query_scalar("SELECT revision FROM month_snapshot_current WHERE month = '2026-01'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(current, vec![3]);
}

#[tokio::test]
async fn a_revision_must_follow_the_chain() {
    let (_db, pool) = setup().await;
    insert_snapshot(&pool, 1, "2026-01", Some(1), 1, None, None)
        .await
        .unwrap();
    insert_snapshot(&pool, 2, "2026-02", Some(1), 1, None, None)
        .await
        .unwrap();

    // A second revision 1 for the same month and workplace.
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-01", Some(1), 1, None, None).await,
        "UNIQUE constraint failed",
    );
    // Skipping a revision number.
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-01", Some(1), 3, Some(1), Some("x")).await,
        "a revision must supersede the previous revision",
    );
    // Superseding a row of another month.
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-01", Some(1), 2, Some(2), Some("x")).await,
        "a revision must supersede the previous revision",
    );
    // Superseding the combined row from a workplace row.
    insert_snapshot(&pool, 3, "2026-01", None, 1, None, None)
        .await
        .unwrap();
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-01", Some(1), 2, Some(3), Some("x")).await,
        "a revision must supersede the previous revision",
    );
    // A revision without a reason.
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-01", Some(1), 2, Some(1), None).await,
        "CHECK constraint failed",
    );
    // Revision 1 cannot supersede anything.
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-03", Some(1), 1, Some(1), Some("x")).await,
        "CHECK constraint failed",
    );
    // Two revisions 2 of the same row (a fork) are refused.
    insert_snapshot(&pool, 4, "2026-01", Some(1), 2, Some(1), Some("fix"))
        .await
        .unwrap();
    assert_db_error(
        insert_snapshot(&pool, 10, "2026-01", Some(1), 2, Some(1), Some("fork")).await,
        "UNIQUE constraint failed",
    );
}

#[tokio::test]
async fn the_combined_snapshot_is_unique_per_month_and_revision() {
    let (_db, pool) = setup().await;
    insert_snapshot(&pool, 1, "2026-01", None, 1, None, None)
        .await
        .unwrap();
    assert_db_error(
        insert_snapshot(&pool, 2, "2026-01", None, 1, None, None).await,
        "UNIQUE constraint failed",
    );
    insert_snapshot(&pool, 2, "2026-01", None, 2, Some(1), Some("fix"))
        .await
        .unwrap();
}

#[tokio::test]
async fn the_snapshot_pdf_is_immutable() {
    let (_db, pool) = setup().await;
    insert_snapshot(&pool, 1, "2026-01", Some(1), 1, None, None)
        .await
        .unwrap();
    sqlx::query("INSERT INTO month_snapshot_pdf (snapshot_id, pdf_blob, sha256) VALUES (1, x'255044462D', zeroblob(32))")
        .execute(&pool)
        .await
        .unwrap();
    assert_db_error(
        sqlx::query("UPDATE month_snapshot_pdf SET pdf_blob = x'00' WHERE snapshot_id = 1")
            .execute(&pool)
            .await,
        "month_snapshot_pdf rows are immutable",
    );
    assert_db_error(
        sqlx::query("DELETE FROM month_snapshot_pdf WHERE snapshot_id = 1")
            .execute(&pool)
            .await,
        "month_snapshot_pdf rows are immutable",
    );
}

#[tokio::test]
async fn tax_parameters_versions_and_the_audit_log_cannot_be_rewritten() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query("UPDATE tax_parameters SET params_json = '{}' WHERE id = 1")
            .execute(&pool)
            .await,
        "tax_parameters rows are immutable",
    );
    sqlx::query("INSERT INTO audit_log (entity, entity_id, action, after_json) VALUES ('workplace', '1', 'create', '{\"name\":\"A\"}')")
        .execute(&pool)
        .await
        .unwrap();
    assert_db_error(
        sqlx::query("UPDATE audit_log SET action = 'x'")
            .execute(&pool)
            .await,
        "audit_log is append-only",
    );
    assert_db_error(
        sqlx::query("DELETE FROM audit_log").execute(&pool).await,
        "audit_log is append-only",
    );
    assert_db_error(
        sqlx::query(
            "INSERT INTO audit_log (entity, action, before_json) VALUES ('x', 'y', 'not json')",
        )
        .execute(&pool)
        .await,
        "CHECK constraint failed",
    );
}

// ---------------------------------------------------------------- invariant 4: one open shift

#[tokio::test]
async fn two_open_shifts_fail() {
    let (_db, pool) = setup().await;
    insert_shift(&pool, SHIFT_A, 1_774_591_200, None)
        .await
        .unwrap();
    assert_db_error(
        insert_shift(&pool, SHIFT_B, 1_774_600_000, None).await,
        "UNIQUE constraint failed",
    );

    // Closed shifts never conflict.
    insert_shift(&pool, SHIFT_B, 1_774_500_000, Some(1_774_510_000))
        .await
        .unwrap();

    // Closing the open shift allows a new one.
    sqlx::query("UPDATE shift SET end_utc = 1774620000, updated_at = unixepoch() WHERE id = ?1")
        .bind(SHIFT_A)
        .execute(&pool)
        .await
        .unwrap();
    insert_shift(&pool, SHIFT_C, 1_774_630_000, None)
        .await
        .unwrap();

    // Re-opening a closed shift while another is open fails.
    assert_db_error(
        sqlx::query("UPDATE shift SET end_utc = NULL WHERE id = ?1")
            .bind(SHIFT_A)
            .execute(&pool)
            .await,
        "UNIQUE constraint failed",
    );
}

#[tokio::test]
async fn a_soft_deleted_open_shift_does_not_block_a_new_one() {
    let (_db, pool) = setup().await;
    insert_shift(&pool, SHIFT_A, 1_774_591_200, None)
        .await
        .unwrap();
    sqlx::query("UPDATE shift SET deleted_at = unixepoch() WHERE id = ?1")
        .bind(SHIFT_A)
        .execute(&pool)
        .await
        .unwrap();
    insert_shift(&pool, SHIFT_B, 1_774_600_000, None)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_same_shift_uuid_is_stored_once() {
    let (_db, pool) = setup().await;
    insert_shift(&pool, SHIFT_A, 1_774_591_200, Some(1_774_600_000))
        .await
        .unwrap();
    assert_db_error(
        insert_shift(&pool, SHIFT_A, 1_774_591_200, Some(1_774_600_000)).await,
        "UNIQUE constraint failed",
    );
    // Only canonical lowercase UUIDs are accepted.
    assert_db_error(
        insert_shift(&pool, "0B9E4F0C-6A51-4D6E-9A3B-1F2E3D4C5B6A", 1, Some(2)).await,
        "CHECK constraint failed",
    );
    assert_db_error(
        insert_shift(&pool, "not-a-uuid", 1, Some(2)).await,
        "CHECK constraint failed",
    );
}

// ---------------------------------------------------------------- other constraints

#[tokio::test]
async fn workplace_schedule_type_and_week_days_are_constrained() {
    let (_db, pool) = setup().await;
    let insert = |schedule: &'static str, days: i64| {
        let pool = pool.clone();
        async move {
            sqlx::query(
                "INSERT INTO workplace (name, colour, schedule_type, week_days, start_date, \
                 ni_enabled, health_enabled, travel_enabled) VALUES ('B', '#000000', ?1, ?2, '2025-01-01', 1, 1, 0)",
            )
            .bind(schedule)
            .bind(days)
            .execute(&pool)
            .await
            .map(|_| ())
        }
    };
    assert_db_error(insert("night_only", 5).await, "CHECK constraint failed");
    assert_db_error(insert("shift_based", 7).await, "CHECK constraint failed");
    assert_db_error(insert("day_five_day", 6).await, "CHECK constraint failed");
    insert("day_five_day", 5).await.unwrap();
    insert("shift_based", 5).await.unwrap();
    insert("shift_based", 6).await.unwrap();

    assert_db_error(
        sqlx::query("UPDATE workplace SET colour = 'red' WHERE id = 1")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    assert_db_error(
        sqlx::query("UPDATE workplace SET ni_enabled = 2 WHERE id = 1")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
}

#[tokio::test]
async fn foreign_keys_are_enforced() {
    let (_db, pool) = setup().await;
    assert_db_error(
        sqlx::query(
            "INSERT INTO shift (id, workplace_id, start_utc, source) VALUES (?1, 99, 0, 'clock')",
        )
        .bind(SHIFT_A)
        .execute(&pool)
        .await,
        "FOREIGN KEY constraint failed",
    );
}

#[tokio::test]
async fn auth_tables_hold_only_hashes_and_one_user() {
    let (_db, pool) = setup().await;
    // A readable password is refused: only an Argon2id PHC string fits the column.
    assert_db_error(
        sqlx::query("INSERT INTO user (id, username, password_hash, password_changed_at) VALUES (1, 'owner', 'hunter2', 0)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    assert_db_error(
        sqlx::query(
            "INSERT INTO user (id, username, password_hash, recovery_phrase_hash, password_changed_at) \
             VALUES (1, 'owner', '$argon2id$v=19$m=65536,t=3,p=1$c2FsdA$aGFzaA', 'ABCD-EFGH', 0)",
        )
        .execute(&pool)
        .await,
        "CHECK constraint failed",
    );
    sqlx::query("INSERT INTO user (id, username, password_hash, password_changed_at) VALUES (1, 'owner', '$argon2id$v=19$m=65536,t=3,p=1$c2FsdA$aGFzaA', 0)")
        .execute(&pool)
        .await
        .unwrap();
    // A second user cannot exist.
    assert_db_error(
        sqlx::query("INSERT INTO user (id, username, password_hash, password_changed_at) VALUES (2, 'other', '$argon2id$x', 0)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );

    // Session tokens: only a 32-byte SHA-256 digest fits, never a readable token.
    assert_db_error(
        sqlx::query("INSERT INTO session (user_id, token_hash, created_at, last_seen, expires_at, idle_expires_at) VALUES (1, 'readable-token', 100, 100, 1000, 500)")
            .execute(&pool)
            .await,
        "cannot store TEXT value in BLOB column",
    );
    assert_db_error(
        sqlx::query("INSERT INTO session (user_id, token_hash, created_at, last_seen, expires_at, idle_expires_at) VALUES (1, zeroblob(16), 100, 100, 1000, 500)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    // Idle expiry may never pass the absolute expiry.
    assert_db_error(
        sqlx::query("INSERT INTO session (user_id, token_hash, created_at, last_seen, expires_at, idle_expires_at) VALUES (1, zeroblob(32), 100, 100, 1000, 1001)")
            .execute(&pool)
            .await,
        "CHECK constraint failed",
    );
    sqlx::query("INSERT INTO session (user_id, token_hash, created_at, last_seen, expires_at, idle_expires_at) VALUES (1, zeroblob(32), 100, 100, 1000, 500)")
        .execute(&pool)
        .await
        .unwrap();
}
