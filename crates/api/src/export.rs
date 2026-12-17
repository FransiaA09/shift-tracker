//! `GET /api/export` and `POST /api/import` (T4.5): every record of the app's data tables.
//! The session cookie is enough (D14 light process; no password re-prompt).
//!
//! - JSON (`?format=json`, the default): `{format, schema_version, exported_at, tables}` where
//!   `tables` maps each data table to its rows (column → integer, text or null), in id order.
//!   Ids are kept, so links between rows survive a round trip.
//! - CSV (`?format=csv`): all tables in one file, one section per table: a line with the table
//!   name, a header row, the rows, then an empty line. RFC 4180 quoting; text starting with `=`,
//!   `+`, `-`, `@` is prefixed with `'` so a spreadsheet does not run it as a formula.
//! - Import takes a JSON export into an **empty** database (409 `database_not_empty` otherwise):
//!   every data table must be empty; the login user and sessions are not part of the data.
//!   The whole import is one transaction; any constraint failure is `422 invalid_import`.
//!
//! Not exported: `user`, `session` (secrets), `audit_log` (history of this installation) and
//! `month_snapshot_pdf` (unused binary table). The database's own constraints validate imports.

#![allow(clippy::missing_errors_doc)]

use axum::Json;
use axum::extract::{RawQuery, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_TYPE};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
// Dynamic SQL here only ever names TABLES entries and their columns read from
// pragma_table_info; every value is a bound parameter.
use sqlx::{AssertSqlSafe, SqliteConnection};

use crate::auth::handlers::{ApiError, ApiJson};
use crate::time::{format_date, format_instant, query_param};
use crate::{AppState, audit, db, workplaces};

/// Export format name.
const FORMAT: &str = "shift-tracker-export";

/// Data tables in foreign-key order (parents first).
pub const TABLES: &[&str] = &[
    "workplace",
    "rate_history",
    "pay_rule",
    "travel_history",
    "leave_entitlement",
    "shift",
    "leave_entry",
    "bonus",
    "payslip_actual",
    "tax_profile",
    "day_mark",
    "tax_parameters",
    "month_snapshot",
];

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Export {
    pub format: String,
    /// The last migration applied when the export was made; import needs the same.
    pub schema_version: i64,
    pub exported_at: String,
    pub tables: Map<String, Value>,
}

fn schema_version() -> i64 {
    db::MIGRATIONS.last().map_or(0, |m| m.version)
}

async fn columns(conn: &mut SqliteConnection, table: &str) -> Result<Vec<String>, ApiError> {
    // `table` is always one of TABLES (static names), never user input.
    Ok(
        sqlx::query_scalar("SELECT name FROM pragma_table_info(?1) ORDER BY cid")
            .bind(table)
            .fetch_all(conn)
            .await?,
    )
}

/// Rows of `table` as JSON objects (SQLite builds them; integer, text and null only).
async fn rows(conn: &mut SqliteConnection, table: &str) -> Result<Vec<Value>, ApiError> {
    let cols = columns(conn, table).await?;
    let pairs = cols
        .iter()
        .map(|c| format!("'{c}', \"{c}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "SELECT coalesce(json_group_array(json(o)), '[]') FROM \
         (SELECT json_object({pairs}) AS o FROM \"{table}\" ORDER BY rowid)"
    );
    let text: String = sqlx::query_scalar(AssertSqlSafe(sql))
        .fetch_one(conn)
        .await?;
    match serde_json::from_str(&text) {
        Ok(Value::Array(a)) => Ok(a),
        _ => Err(ApiError::Internal),
    }
}

fn csv_cell(v: &Value) -> String {
    let text = match v {
        Value::Null => return String::new(),
        Value::String(s) => {
            if s.starts_with(['=', '+', '-', '@', '\t', '\r']) {
                format!("'{s}")
            } else {
                s.clone()
            }
        }
        other => other.to_string(),
    };
    if text.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", text.replace('"', "\"\""))
    } else {
        text
    }
}

fn attachment(content_type: &str, file: &str, body: Vec<u8>) -> Response {
    (
        [
            (CONTENT_TYPE, content_type.to_owned()),
            (
                CONTENT_DISPOSITION,
                format!("attachment; filename=\"{file}\""),
            ),
            (CACHE_CONTROL, "no-store".to_owned()),
        ],
        body,
    )
        .into_response()
}

/// `GET /api/export?format=json|csv` → the whole data set as a download
/// (`shift-tracker-export-YYYY-MM-DD.json|csv`, today's date in Asia/Jerusalem).
pub async fn export(
    State(state): State<AppState>,
    RawQuery(query): RawQuery,
) -> Result<Response, ApiError> {
    let format = query_param(query.as_deref(), "format").unwrap_or("json");
    if !matches!(format, "json" | "csv") {
        return Err(ApiError::InvalidInput("invalid_query"));
    }
    let file = format!(
        "shift-tracker-export-{}.{format}",
        format_date(workplaces::today(&state)?)
    );
    let mut conn = state.pool.acquire().await?;
    if format == "json" {
        let mut tables = Map::new();
        for t in TABLES {
            tables.insert((*t).to_owned(), Value::Array(rows(&mut conn, t).await?));
        }
        let e = Export {
            format: FORMAT.to_owned(),
            schema_version: schema_version(),
            exported_at: format_instant(state.clock.now()),
            tables,
        };
        let body = serde_json::to_vec_pretty(&e).map_err(|_| ApiError::Internal)?;
        return Ok(attachment("application/json", &file, body));
    }
    let mut out = String::new();
    for t in TABLES {
        let cols = columns(&mut conn, t).await?;
        out.push_str(t);
        out.push_str("\r\n");
        out.push_str(&cols.join(","));
        out.push_str("\r\n");
        for row in rows(&mut conn, t).await? {
            let line: Vec<String> = cols
                .iter()
                .map(|c| csv_cell(row.get(c).unwrap_or(&Value::Null)))
                .collect();
            out.push_str(&line.join(","));
            out.push_str("\r\n");
        }
        out.push_str("\r\n");
    }
    Ok(attachment(
        "text/csv; charset=utf-8",
        &file,
        out.into_bytes(),
    ))
}

fn invalid() -> ApiError {
    ApiError::InvalidInput("invalid_import")
}

/// `POST /api/import` (a JSON export) → 200 `{imported: {table: count}}`. 409
/// `database_not_empty`; 422 `invalid_import`.
pub async fn import(
    State(state): State<AppState>,
    ApiJson(body): ApiJson<Export>,
) -> Result<Json<Value>, ApiError> {
    if body.format != FORMAT || body.schema_version != schema_version() {
        return Err(invalid());
    }
    if body.tables.keys().any(|k| !TABLES.contains(&k.as_str())) {
        return Err(invalid());
    }
    let now = state.clock.now();
    let mut tx = state.pool.begin().await?;
    for t in TABLES {
        let n: i64 = sqlx::query_scalar(AssertSqlSafe(format!("SELECT count(*) FROM \"{t}\"")))
            .fetch_one(&mut *tx)
            .await?;
        if n > 0 {
            return Err(ApiError::Conflict("database_not_empty"));
        }
    }
    let empty = Vec::new();
    let mut counts = Map::new();
    for t in TABLES {
        let cols = columns(&mut tx, t).await?;
        let list = match body.tables.get(*t) {
            None => &empty,
            Some(Value::Array(a)) => a,
            Some(_) => return Err(invalid()),
        };
        for row in list {
            let obj = row.as_object().ok_or_else(invalid)?;
            if obj.keys().any(|k| !cols.contains(k)) {
                return Err(invalid());
            }
            let present: Vec<&String> = cols.iter().filter(|c| obj.contains_key(*c)).collect();
            if present.is_empty() {
                return Err(invalid());
            }
            let sql = format!(
                "INSERT INTO \"{t}\" ({}) VALUES ({})",
                present
                    .iter()
                    .map(|c| format!("\"{c}\""))
                    .collect::<Vec<_>>()
                    .join(", "),
                (1..=present.len())
                    .map(|i| format!("?{i}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
            let mut q = sqlx::query(AssertSqlSafe(sql));
            for c in &present {
                q = match &obj[c.as_str()] {
                    Value::Null => q.bind(None::<i64>),
                    Value::Number(n) => q.bind(n.as_i64().ok_or_else(invalid)?),
                    Value::String(s) => q.bind(s.clone()),
                    _ => return Err(invalid()),
                };
            }
            q.execute(&mut *tx).await.map_err(|err| {
                tracing::warn!(table = t, error = %err, "import row refused");
                invalid()
            })?;
        }
        counts.insert((*t).to_owned(), json!(list.len()));
    }
    audit::record(
        &mut *tx,
        audit::Entry {
            at: now,
            entity: "import",
            entity_id: None,
            action: "import",
            before: None,
            after: Some(Value::Object(counts.clone())),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(Json(json!({ "imported": counts })))
}
