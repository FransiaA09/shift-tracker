//! Phase 4 (owner scope 2026-12-17) over a real socket with temporary SQLite files:
//! calendar day marks (T4.1), the monthly PDF from live data (T4.3), export and import (T4.5).
//!
//! Set `SHIFT_PDF_SAMPLE` to a file path to keep the sample PDF for text extraction and page
//! images (manual check, ADR-0005).

#![allow(clippy::too_many_lines)]

mod common;

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use common::TempDb;
use serde_json::{Value, json};
use shift_api::auth::account;
use shift_api::clock::Clock;
use shift_api::{AppState, server};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const USER: &str = "owner";
const PASSWORD: &str = "first password";
/// 2027-01-15T08:00:00Z.
const T0: i64 = 1_800_000_000;

#[derive(Debug)]
struct TestClock(AtomicI64);

impl Clock for TestClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Resp {
    status: u16,
    headers: String,
    body: Vec<u8>,
}

impl Resp {
    fn text(&self) -> String {
        String::from_utf8(self.body.clone()).expect("utf-8 body")
    }
    fn json(&self) -> Value {
        serde_json::from_slice(&self.body).unwrap_or_else(|_| panic!("json: {}", self.text()))
    }
    fn header(&self, name: &str) -> Option<String> {
        let prefix = format!("{}: ", name.to_ascii_lowercase());
        self.headers.lines().find_map(|l| {
            l.to_ascii_lowercase()
                .starts_with(&prefix)
                .then(|| l[prefix.len()..].to_owned())
        })
    }
}

struct App {
    addr: SocketAddr,
    cookie: String,
    _db: TempDb,
}

impl App {
    async fn start() -> Self {
        let db = TempDb::new();
        let pool = db.migrated().await;
        account::create_user(&pool, T0, USER, PASSWORD.to_owned())
            .await
            .unwrap();
        let clock = Arc::new(TestClock(AtomicI64::new(T0)));
        let state = AppState::with_clock(pool, clock).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(server::serve(listener, state, std::future::pending()));
        let mut app = Self {
            addr,
            cookie: String::new(),
            _db: db,
        };
        let r = app
            .send(
                "POST",
                "/api/auth/login",
                Some(json!({ "username": USER, "password": PASSWORD })),
                false,
            )
            .await;
        assert_eq!(r.status, 204);
        app.cookie = r
            .headers
            .to_ascii_lowercase()
            .lines()
            .filter_map(|l| l.strip_prefix("set-cookie: __host-session="))
            .map(|v| v.split(';').next().unwrap_or("").to_owned())
            .find(|v| !v.is_empty())
            .expect("session cookie");
        app
    }

    async fn send(&self, method: &str, path: &str, body: Option<Value>, cookie: bool) -> Resp {
        let mut stream = TcpStream::connect(self.addr).await.unwrap();
        let body = body.map_or_else(String::new, |b| b.to_string());
        let mut req =
            format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
        if cookie {
            write!(req, "Cookie: __Host-session={}\r\n", self.cookie).unwrap();
        }
        if !body.is_empty() {
            req.push_str("Content-Type: application/json\r\n");
        }
        write!(req, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        tokio::time::timeout(Duration::from_secs(60), stream.read_to_end(&mut raw))
            .await
            .expect("response in time")
            .unwrap();
        let split = raw
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .expect("separator");
        let head = String::from_utf8(raw[..split].to_vec()).unwrap();
        let (status, headers) = head.split_once("\r\n").unwrap_or((&head, ""));
        let mut body = raw[split + 4..].to_vec();
        if headers
            .to_ascii_lowercase()
            .contains("transfer-encoding: chunked")
        {
            body = dechunk(&body);
        }
        Resp {
            status: status.split(' ').nth(1).unwrap().parse().unwrap(),
            headers: headers.to_owned(),
            body,
        }
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> Resp {
        self.send(method, path, body, true).await
    }

    async fn ok(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let r = self.call(method, path, body).await;
        assert!(
            (200..300).contains(&r.status),
            "{method} {path}: {} {}",
            r.status,
            String::from_utf8_lossy(&r.body)
        );
        if r.body.is_empty() {
            Value::Null
        } else {
            r.json()
        }
    }

    async fn workplace(&self, name: &str, rate: i64) -> i64 {
        let wp = self
            .ok(
                "POST",
                "/api/workplaces",
                Some(json!({
                    "name": name, "colour": "#123456", "schedule_type": "shift_based",
                    "week_days": 6, "start_date": "2026-01-01", "daily_standard_minutes": null,
                    "travel_enabled": true, "travel_monthly_agorot": 25_000,
                    "ni_enabled": true, "health_enabled": true,
                })),
            )
            .await;
        let id = wp["id"].as_i64().unwrap();
        self.ok(
            "POST",
            &format!("/api/workplaces/{id}/rates"),
            Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": rate })),
        )
        .await;
        id
    }

    async fn shift(&self, id: &str, wp: i64, start: &str, end: &str, note: Option<&str>) {
        self.ok(
            "PUT",
            &format!("/api/shifts/{id}"),
            Some(
                json!({ "workplace_id": wp, "start_utc": start, "end_utc": end,
                         "break_minutes": 30, "source": "manual", "note": note }),
            ),
        )
        .await;
    }

    /// A small but complete data set in December 2026.
    async fn populate(&self) -> i64 {
        let a = self.workplace("מסעדה Café #panic(\"x\") ]", 5_000).await;
        let b = self.workplace("מחסן", 4_500).await;
        self.shift(
            "3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b",
            a,
            "2026-12-01T06:00:00Z",
            "2026-12-01T14:30:00Z",
            Some("=1+1, \"quoted\""),
        )
        .await;
        // Night shift across midnight, Thursday 10 Dec 22:00 to Friday 06:00 local.
        self.shift(
            "4a3b2c1d-0e9f-4a8b-9c7d-6e5f4a3b2c1d",
            b,
            "2026-12-10T20:00:00Z",
            "2026-12-11T04:00:00Z",
            None,
        )
        .await;
        self.ok(
            "POST",
            "/api/bonuses",
            Some(json!({ "workplace_id": a, "month": "2026-12", "amount_agorot": 50_000 })),
        )
        .await;
        self.ok(
            "POST",
            "/api/day-marks",
            Some(json!({ "date": "2026-12-20", "kind": "vacation", "note": "טיול" })),
        )
        .await;
        self.ok(
            "POST",
            "/api/day-marks",
            Some(json!({ "date": "2026-12-21", "workplace_id": b, "kind": "sick" })),
        )
        .await;
        a
    }
}

fn dechunk(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let line_end = body.windows(2).position(|w| w == b"\r\n").unwrap();
        let size_text = std::str::from_utf8(&body[..line_end]).unwrap();
        let size = usize::from_str_radix(size_text.split(';').next().unwrap().trim(), 16).unwrap();
        body = &body[line_end + 2..];
        if size == 0 {
            return out;
        }
        out.extend_from_slice(&body[..size]);
        body = &body[size + 2..];
    }
}

#[tokio::test]
async fn new_routes_need_a_session() {
    let app = App::start().await;
    for (method, path) in [
        ("GET", "/api/day-marks?month=2026-12"),
        ("POST", "/api/day-marks"),
        ("PUT", "/api/day-marks/1"),
        ("DELETE", "/api/day-marks/1"),
        ("GET", "/api/months/2026-12/pdf"),
        ("GET", "/api/export?format=json"),
        ("POST", "/api/import"),
    ] {
        let r = app.send(method, path, None, false).await;
        assert_eq!(r.status, 401, "{method} {path}");
    }
}

#[tokio::test]
async fn day_marks_crud_is_idempotent_and_validated() {
    let app = App::start().await;
    let wp = app.workplace("A", 5_000).await;

    let r = app
        .call(
            "POST",
            "/api/day-marks",
            Some(json!({ "date": "2026-12-20", "kind": "vacation" })),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.text());
    let first = r.json();
    assert_eq!(first["workplace_id"], Value::Null);
    assert_eq!(first["note"], Value::Null);

    // A replay finds the same row and applies the note.
    let r = app
        .call(
            "POST",
            "/api/day-marks",
            Some(json!({ "date": "2026-12-20", "kind": "vacation", "note": "x" })),
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["id"], first["id"]);

    // Same date, other kind or workplace: separate marks.
    let sick = app
        .ok(
            "POST",
            "/api/day-marks",
            Some(json!({ "date": "2026-12-20", "kind": "sick", "workplace_id": wp })),
        )
        .await;
    assert_ne!(sick["id"], first["id"]);

    let list = app.ok("GET", "/api/day-marks?month=2026-12", None).await;
    assert_eq!(list.as_array().unwrap().len(), 2);
    let range = app
        .ok("GET", "/api/day-marks?from=2026-12-21&to=2026-12-31", None)
        .await;
    assert_eq!(range.as_array().unwrap().len(), 0);

    // Editing into an existing (date, workplace, kind) is refused.
    let id = first["id"].as_i64().unwrap();
    let r = app
        .call(
            "PUT",
            &format!("/api/day-marks/{id}"),
            Some(json!({ "date": "2026-12-20", "kind": "sick", "workplace_id": wp })),
        )
        .await;
    assert_eq!(r.status, 409);
    assert_eq!(r.json()["error"], "day_mark_exists");

    let moved = app
        .ok(
            "PUT",
            &format!("/api/day-marks/{id}"),
            Some(json!({ "date": "2026-12-22", "kind": "vacation", "note": "  " })),
        )
        .await;
    assert_eq!(moved["date"], "2026-12-22");
    assert_eq!(moved["note"], Value::Null, "blank note becomes null");

    for (body, code) in [
        (
            json!({ "date": "2026-02-30", "kind": "sick" }),
            "invalid_date",
        ),
        (
            json!({ "date": "2026-12-01", "kind": "other" }),
            "invalid_body",
        ),
        (
            json!({ "date": "2026-12-01", "kind": "sick", "extra": 1 }),
            "invalid_body",
        ),
        (
            json!({ "date": "2026-12-01", "kind": "sick", "workplace_id": 999 }),
            "unknown_workplace",
        ),
        (
            json!({ "date": "2026-12-01", "kind": "sick", "note": "x".repeat(2001) }),
            "invalid_note",
        ),
    ] {
        let r = app.call("POST", "/api/day-marks", Some(body)).await;
        assert_eq!(r.status, 422);
        assert_eq!(r.json()["error"], code);
    }
    for q in ["", "?month=2026-13", "?from=2026-01-01&to=2027-06-01"] {
        let r = app.call("GET", &format!("/api/day-marks{q}"), None).await;
        assert_eq!(r.status, 422, "{q}");
    }

    assert_eq!(
        app.call("DELETE", &format!("/api/day-marks/{id}"), None)
            .await
            .status,
        204
    );
    assert_eq!(
        app.call("DELETE", &format!("/api/day-marks/{id}"), None)
            .await
            .status,
        204,
        "idempotent"
    );
    assert_eq!(
        app.call("DELETE", "/api/day-marks/999", None).await.status,
        404
    );
    let r = app
        .call(
            "PUT",
            &format!("/api/day-marks/{id}"),
            Some(json!({ "date": "2026-12-22", "kind": "vacation" })),
        )
        .await;
    assert_eq!(r.status, 404, "a deleted mark is not edited");

    // Marks do not touch pay.
    let totals = app.ok("GET", "/api/totals?month=2026-12", None).await;
    assert_eq!(totals["combined"]["gross_agorot"], 0);
    let audit = app.ok("GET", "/api/day-marks?month=2026-12", None).await;
    assert_eq!(audit.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn month_pdf_is_a_deterministic_hebrew_report() {
    let app = App::start().await;
    app.populate().await;

    // Without credit points the report still renders (no net estimate).
    let r = app.call("GET", "/api/months/2026-12/pdf", None).await;
    assert_eq!(r.status, 200);
    app.ok(
        "PUT",
        "/api/tax-profile/2026",
        Some(json!({ "credit_points_hundredths": 600 })),
    )
    .await;

    let r = app.call("GET", "/api/months/2026-12/pdf", None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.header("content-type").as_deref(), Some("application/pdf"));
    assert_eq!(
        r.header("content-disposition").as_deref(),
        Some("attachment; filename=\"shifts-2026-12.pdf\"")
    );
    assert!(r.body.starts_with(b"%PDF-"), "a PDF");
    let again = app.call("GET", "/api/months/2026-12/pdf", None).await;
    assert_eq!(r.body, again.body, "same data, same bytes");
    if let Ok(path) = std::env::var("SHIFT_PDF_SAMPLE") {
        std::fs::write(path, &r.body).unwrap();
    }

    // An empty month renders too; a bad month is refused.
    assert_eq!(
        app.call("GET", "/api/months/2026-05/pdf", None)
            .await
            .status,
        200
    );
    for bad in ["2026-13", "2026-1", "1999-12", "x"] {
        let r = app
            .call("GET", &format!("/api/months/{bad}/pdf"), None)
            .await;
        assert_eq!(r.status, 422, "{bad}");
        assert_eq!(r.json()["error"], "invalid_month");
    }
}

#[tokio::test]
async fn export_import_round_trip_is_identical() {
    let a = App::start().await;
    a.populate().await;
    a.ok(
        "PUT",
        "/api/tax-profile/2026",
        Some(json!({ "credit_points_hundredths": 600 })),
    )
    .await;
    let r = a.call("GET", "/api/export?format=json", None).await;
    assert_eq!(r.status, 200);
    assert_eq!(
        r.header("content-disposition").as_deref(),
        Some("attachment; filename=\"shift-tracker-export-2027-01-15.json\"")
    );
    let first = r.json();
    assert_eq!(first["format"], "shift-tracker-export");
    assert_eq!(first["tables"]["shift"].as_array().unwrap().len(), 2);
    assert_eq!(first["tables"]["day_mark"].as_array().unwrap().len(), 2);
    assert!(first["tables"].get("user").is_none(), "no login data");
    assert!(first["tables"].get("session").is_none(), "no login data");

    let b = App::start().await;
    let imported = b.ok("POST", "/api/import", Some(first.clone())).await;
    assert_eq!(imported["imported"]["shift"], 2);
    let second = b.ok("GET", "/api/export?format=json", None).await;
    assert_eq!(first, second, "export -> import -> export is identical");
    // The imported data works: same totals.
    assert_eq!(
        a.ok("GET", "/api/estimate?month=2026-12", None).await,
        b.ok("GET", "/api/estimate?month=2026-12", None).await
    );

    // Only into an empty database.
    let r = b.call("POST", "/api/import", Some(first.clone())).await;
    assert_eq!(r.status, 409);
    assert_eq!(r.json()["error"], "database_not_empty");

    // Malformed files are refused and leave nothing behind.
    let c = App::start().await;
    let mut bad_version = first.clone();
    bad_version["schema_version"] = json!(1);
    let mut bad_table = first.clone();
    bad_table["tables"]["user"] = json!([]);
    let mut bad_column = first.clone();
    bad_column["tables"]["workplace"][0]["password"] = json!("x");
    let mut bad_value = first.clone();
    bad_value["tables"]["shift"][0]["break_minutes"] = json!(-5);
    let mut bad_link = first.clone();
    bad_link["tables"]["shift"][0]["workplace_id"] = json!(999);
    for body in [bad_version, bad_table, bad_column, bad_value, bad_link] {
        let r = c.call("POST", "/api/import", Some(body)).await;
        assert_eq!(r.status, 422, "{}", r.text());
        assert_eq!(r.json()["error"], "invalid_import");
    }
    let empty = c.ok("GET", "/api/export?format=json", None).await;
    assert!(
        empty["tables"]
            .as_object()
            .unwrap()
            .values()
            .all(|t| t.as_array().unwrap().is_empty()),
        "a refused import writes nothing"
    );
}

#[tokio::test]
async fn csv_export_has_every_table() {
    let app = App::start().await;
    app.populate().await;
    let r = app.call("GET", "/api/export?format=csv", None).await;
    assert_eq!(r.status, 200);
    assert_eq!(
        r.header("content-type").as_deref(),
        Some("text/csv; charset=utf-8")
    );
    assert_eq!(
        r.header("content-disposition").as_deref(),
        Some("attachment; filename=\"shift-tracker-export-2027-01-15.csv\"")
    );
    let text = r.text();
    for t in ["workplace", "rate_history", "shift", "bonus", "day_mark"] {
        assert!(
            text.contains(&format!("\r\n{t}\r\n")) || text.starts_with(&format!("{t}\r\n")),
            "{t}"
        );
    }
    assert!(text.contains("\r\nshift\r\nid,workplace_id,start_utc,end_utc,"));
    // Quoting and the formula guard.
    assert!(text.contains("\"'=1+1, \"\"quoted\"\"\""), "{text}");
    assert!(text.contains("\"מסעדה Café #panic(\"\"x\"\") ]\""));

    assert_eq!(
        app.call("GET", "/api/export?format=xml", None).await.status,
        422
    );
}
