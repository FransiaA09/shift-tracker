//! Release 1 endpoints (workplaces, rates, minimum wage, shifts, holidays, totals) over a real
//! socket with a temporary SQLite file.

// Scenario tests read top to bottom; splitting them would hide the sequence.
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
use sqlx::SqlitePool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const USER: &str = "owner";
const PASSWORD: &str = "first password";
/// 2027-01-15T08:00:00Z.
const T0: i64 = 1_800_000_000;

const S1: &str = "3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b";
const S2: &str = "0a1b2c3d-4e5f-4a6b-9c7d-8e9fa0b1c2d3";
const S3: &str = "11111111-2222-4333-a444-555555555555";
const S4: &str = "22222222-3333-4444-b555-666666666666";
const S5: &str = "33333333-4444-4555-8666-777777777777";

#[derive(Debug)]
struct TestClock(AtomicI64);

impl Clock for TestClock {
    fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

struct Resp {
    status: u16,
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("json body: {}", self.body))
    }
}

struct App {
    addr: SocketAddr,
    clock: Arc<TestClock>,
    pool: SqlitePool,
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
        let state = AppState::with_clock(pool.clone(), clock.clone()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(server::serve(listener, state, std::future::pending()));
        let mut app = Self {
            addr,
            clock,
            pool,
            cookie: String::new(),
            _db: db,
        };
        app.login().await;
        app
    }

    async fn login(&mut self) {
        let (r, cookie) = self
            .raw(
                "POST",
                "/api/auth/login",
                false,
                Some(json!({ "username": USER, "password": PASSWORD })),
            )
            .await;
        assert_eq!(r.status, 204, "{}", r.body);
        self.cookie = cookie.expect("session cookie");
    }

    async fn raw(
        &self,
        method: &str,
        path: &str,
        with_cookie: bool,
        body: Option<Value>,
    ) -> (Resp, Option<String>) {
        let mut stream = TcpStream::connect(self.addr).await.unwrap();
        let body = body.map_or_else(String::new, |b| b.to_string());
        let mut req =
            format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
        if with_cookie {
            write!(req, "Cookie: __Host-session={}\r\n", self.cookie).unwrap();
        }
        if !body.is_empty() {
            req.push_str("Content-Type: application/json\r\n");
        }
        write!(req, "Content-Length: {}\r\n\r\n{body}", body.len()).unwrap();
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut raw = String::new();
        tokio::time::timeout(Duration::from_secs(20), stream.read_to_string(&mut raw))
            .await
            .expect("response in time")
            .unwrap();
        let (head, body) = raw.split_once("\r\n\r\n").expect("separator");
        let (status, headers) = head.split_once("\r\n").unwrap_or((head, ""));
        let cookie = headers
            .to_ascii_lowercase()
            .lines()
            .filter_map(|l| l.strip_prefix("set-cookie: __host-session="))
            .map(|v| v.split(';').next().unwrap_or("").to_owned())
            .find(|v| !v.is_empty());
        (
            Resp {
                status: status.split(' ').nth(1).unwrap().parse().unwrap(),
                body: body.to_owned(),
            },
            cookie,
        )
    }

    async fn call(&self, method: &str, path: &str, body: Option<Value>) -> Resp {
        self.raw(method, path, true, body).await.0
    }

    async fn audit_count(&self, entity: &str) -> i64 {
        sqlx::query_scalar("SELECT count(*) FROM audit_log WHERE entity = ?1")
            .bind(entity)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn workplace(&self) -> i64 {
        let r = self.call("POST", "/api/workplaces", Some(wp_body())).await;
        assert_eq!(r.status, 201, "{}", r.body);
        r.json()["id"].as_i64().unwrap()
    }

    async fn put_shift(&self, id: &str, body: Value) -> Resp {
        self.call("PUT", &format!("/api/shifts/{id}"), Some(body))
            .await
    }
}

fn wp_body() -> Value {
    json!({
        "name": "  Hospital  ",
        "colour": "#1A2B3C",
        "schedule_type": "shift_based",
        "week_days": 6,
        "start_date": "2025-03-01",
        "daily_standard_minutes": null,
        "travel_enabled": true,
        "travel_monthly_agorot": 22_500,
        "ni_enabled": true,
        "health_enabled": true,
    })
}

fn shift(wp: i64, start: &str, end: Option<&str>) -> Value {
    json!({
        "workplace_id": wp,
        "start_utc": start,
        "end_utc": end,
        "break_minutes": 0,
        "source": "clock",
        "note": null,
    })
}

fn ids(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s["id"].as_str().unwrap().to_owned())
        .collect()
}

#[tokio::test]
async fn new_routes_need_a_session() {
    let app = App::start().await;
    let shift_path = format!("/api/shifts/{S1}");
    for (method, path) in [
        ("GET", "/api/workplaces"),
        ("POST", "/api/workplaces"),
        ("PUT", "/api/workplaces/1"),
        ("POST", "/api/workplaces/1/archive"),
        ("POST", "/api/workplaces/1/unarchive"),
        ("GET", "/api/workplaces/1/rates"),
        ("POST", "/api/workplaces/1/rates"),
        ("PATCH", "/api/workplaces/1/rates/2026-01-01"),
        ("DELETE", "/api/workplaces/1/rates/2026-01-01"),
        ("GET", "/api/minimum-wage"),
        ("GET", "/api/shifts?from=2026-12-01&to=2026-12-31"),
        ("GET", "/api/shifts/open"),
        ("PUT", shift_path.as_str()),
        ("DELETE", shift_path.as_str()),
        ("GET", "/api/holidays?year=2026"),
        ("GET", "/api/totals?month=2026-12"),
    ] {
        let (r, _) = app.raw(method, path, false, None).await;
        assert_eq!(r.status, 401, "{method} {path}");
        assert_eq!(r.json()["error"], "unauthenticated");
    }
}

#[tokio::test]
async fn workplace_create_edit_archive() {
    let app = App::start().await;
    let r = app.call("POST", "/api/workplaces", Some(wp_body())).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let wp = r.json();
    let id = wp["id"].as_i64().unwrap();
    assert_eq!(wp["name"], "Hospital", "trimmed");
    assert_eq!(wp["colour"], "#1a2b3c", "lowercased");
    assert_eq!(wp["schedule_type"], "shift_based");
    assert_eq!(wp["week_days"], 6);
    assert_eq!(wp["travel_monthly_agorot"], 22_500);
    assert_eq!(wp["archived"], false);
    assert_eq!(wp["current_rate_agorot"], Value::Null);
    assert_eq!(wp["below_minimum_wage"], false);
    assert_eq!(wp["pay_rules"], json!([]));

    for (patch, code) in [
        (json!({ "colour": "red" }), "invalid_colour"),
        (json!({ "name": "   " }), "invalid_name"),
        (
            json!({ "schedule_type": "day_five_day", "week_days": 6 }),
            "invalid_week_days",
        ),
        (json!({ "week_days": 7 }), "invalid_week_days"),
        (json!({ "start_date": "2025-02-30" }), "invalid_date"),
        (
            json!({ "daily_standard_minutes": 0 }),
            "invalid_daily_standard",
        ),
        (json!({ "travel_monthly_agorot": -1 }), "invalid_amount"),
        (json!({ "travel_monthly_agorot": 1.5 }), "invalid_body"),
        (json!({ "schedule_type": "nights" }), "invalid_body"),
        (json!({ "surprise": 1 }), "invalid_body"),
        (
            json!({ "pay_rules": [{ "kind": "daily_overtime", "percent_bp": 12_500 }] }),
            "invalid_pay_rule",
        ),
        (
            json!({ "pay_rules": [{ "kind": "daily_overtime", "after_minutes": 60, "percent_bp": 12_500 }] }),
            "invalid_pay_rule",
        ),
        (
            json!({ "pay_rules": [{ "kind": "night", "after_minutes": 60, "percent_bp": 0 }] }),
            "invalid_pay_rule",
        ),
        (
            json!({ "pay_rules": [
                { "kind": "rest_day", "percent_bp": 15_000 },
                { "kind": "rest_day", "percent_bp": 17_500 },
            ] }),
            "invalid_pay_rule",
        ),
    ] {
        let mut body = wp_body();
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        let r = app.call("POST", "/api/workplaces", Some(body)).await;
        assert_eq!(r.status, 422, "{patch}: {}", r.body);
        assert_eq!(r.json()["error"], code, "{patch}");
    }

    // Edit with pay rules; then an edit without pay_rules keeps them.
    let mut body = wp_body();
    body["name"] = json!("Hospital B");
    body["schedule_type"] = json!("day_five_day");
    body["week_days"] = json!(5);
    body["daily_standard_minutes"] = json!(540);
    body["pay_rules"] = json!([
        { "kind": "daily_overtime", "after_minutes": 0, "percent_bp": 12_500 },
        { "kind": "daily_overtime", "after_minutes": 120, "percent_bp": 15_000 },
        { "kind": "rest_day", "after_minutes": null, "percent_bp": 15_000 },
    ]);
    let r = app
        .call("PUT", &format!("/api/workplaces/{id}"), Some(body.clone()))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["schedule_type"], "day_five_day");
    assert_eq!(r.json()["daily_standard_minutes"], 540);
    assert_eq!(r.json()["pay_rules"], body["pay_rules"]);
    body.as_object_mut().unwrap().remove("pay_rules");
    body["name"] = json!("Hospital C");
    let r = app
        .call("PUT", &format!("/api/workplaces/{id}"), Some(body))
        .await;
    assert_eq!(r.json()["name"], "Hospital C");
    assert_eq!(r.json()["pay_rules"].as_array().unwrap().len(), 3);

    let r = app
        .call("PUT", "/api/workplaces/999", Some(wp_body()))
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "workplace_not_found");
    let r = app
        .call("PUT", "/api/workplaces/abc", Some(wp_body()))
        .await;
    assert_eq!(r.status, 404);

    // Archive is idempotent and audited once.
    let before = app.audit_count("workplace").await;
    for _ in 0..2 {
        let r = app
            .call("POST", &format!("/api/workplaces/{id}/archive"), None)
            .await;
        assert_eq!(r.status, 204);
    }
    assert_eq!(app.audit_count("workplace").await, before + 1);
    let second = app.workplace().await;
    let list = app.call("GET", "/api/workplaces", None).await.json();
    let list = list.as_array().unwrap();
    assert_eq!(list.len(), 2, "archived ones included");
    assert_eq!(list[0]["archived"], true);
    assert_eq!(list[0]["pay_rules"].as_array().unwrap().len(), 3);
    assert_eq!(list[1]["id"], second);
    assert_eq!(list[1]["archived"], false);
    let r = app
        .call("POST", &format!("/api/workplaces/{id}/unarchive"), None)
        .await;
    assert_eq!(r.status, 204);
    let list = app.call("GET", "/api/workplaces", None).await.json();
    assert_eq!(list[0]["archived"], false);
    let r = app.call("POST", "/api/workplaces/999/archive", None).await;
    assert_eq!(r.status, 404);
}

#[tokio::test]
async fn rates_apply_from_their_effective_date_and_warn_below_minimum() {
    let mut app = App::start().await;
    let id = app.workplace().await;
    let rates = format!("/api/workplaces/{id}/rates");

    // The minimum wage comes from crates/rules/params; today is 2027-01-15 on the test clock.
    let mw = app.call("GET", "/api/minimum-wage", None).await;
    assert_eq!(mw.status, 200, "{}", mw.body);
    let mw = mw.json();
    assert_eq!(mw["date"], "2027-01-15");
    let min = mw["hourly_agorot"].as_i64().unwrap();
    assert!(min > 0);
    assert!(mw["params_version"].is_string());
    let older = app
        .call("GET", "/api/minimum-wage?date=2025-06-01", None)
        .await
        .json();
    assert!(older["hourly_agorot"].as_i64().unwrap() < min);
    let r = app
        .call("GET", "/api/minimum-wage?date=1990-01-01", None)
        .await;
    assert_eq!(r.status, 404);
    let r = app.call("GET", "/api/minimum-wage?date=soon", None).await;
    assert_eq!(r.status, 422);

    // POST returns 201 with the updated workplace.
    let r = app
        .call(
            "POST",
            &rates,
            Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": min - 1 })),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.json()["id"], id);
    assert_eq!(r.json()["current_rate_agorot"], min - 1);
    assert_eq!(r.json()["below_minimum_wage"], true);

    // Same date again replaces the rate, idempotently.
    for _ in 0..2 {
        let r = app
            .call(
                "POST",
                &rates,
                Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": min + 500 })),
            )
            .await;
        assert_eq!(r.status, 201, "{}", r.body);
        assert_eq!(r.json()["current_rate_agorot"], min + 500);
        assert_eq!(r.json()["below_minimum_wage"], false);
    }
    // A future rate is listed but not current yet, and does not drive the warning.
    let r = app
        .call(
            "POST",
            &rates,
            Some(json!({ "effective_from": "2027-06-01", "hourly_rate_agorot": min - 2 })),
        )
        .await;
    assert_eq!(r.status, 201);
    assert_eq!(r.json()["current_rate_agorot"], min + 500);
    assert_eq!(r.json()["below_minimum_wage"], false);
    // PATCH corrects a rate in place.
    let r = app
        .call(
            "PATCH",
            &format!("{rates}/2027-06-01"),
            Some(json!({ "hourly_rate_agorot": min + 900 })),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let r = app
        .call(
            "PATCH",
            &format!("{rates}/2027-07-01"),
            Some(json!({ "hourly_rate_agorot": min + 900 })),
        )
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "rate_not_found");
    // Once the clock passes the effective date, the new rate is current.
    app.clock.0.store(T0 + 200 * 86_400, Ordering::SeqCst);
    app.login().await; // the old session expired meanwhile
    let wp = &app.call("GET", "/api/workplaces", None).await.json()[0];
    assert_eq!(wp["current_rate_agorot"], min + 900);

    let list = app.call("GET", &rates, None).await.json();
    assert_eq!(
        list,
        json!([
            { "effective_from": "2026-01-01", "hourly_rate_agorot": min + 500, "below_minimum_wage": false },
            { "effective_from": "2027-06-01", "hourly_rate_agorot": min + 900, "below_minimum_wage": false },
        ])
    );
    // create, update (the identical replay is not audited), create, patch.
    assert_eq!(app.audit_count("rate_history").await, 4);

    for (body, code) in [
        (
            json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": 0 }),
            "invalid_amount",
        ),
        (
            json!({ "effective_from": "01/01/2026", "hourly_rate_agorot": 5000 }),
            "invalid_date",
        ),
        (
            json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": "50" }),
            "invalid_body",
        ),
    ] {
        let r = app.call("POST", &rates, Some(body)).await;
        assert_eq!(r.status, 422);
        assert_eq!(r.json()["error"], code);
    }
    let r = app
        .call(
            "POST",
            "/api/workplaces/999/rates",
            Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": 5000 })),
        )
        .await;
    assert_eq!(r.status, 404);

    let r = app
        .call("DELETE", &format!("{rates}/2027-06-01"), None)
        .await;
    assert_eq!(r.status, 204);
    let r = app
        .call("DELETE", &format!("{rates}/2027-06-01"), None)
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "rate_not_found");
    let list = app.call("GET", &rates, None).await.json();
    assert_eq!(list.as_array().unwrap().len(), 1);
}

#[tokio::test]
async fn clock_start_stop_is_idempotent_and_one_shift_stays_open() {
    let app = App::start().await;
    let wp = app.workplace().await;
    let start = shift(wp, "2026-12-16T06:00:00Z", None);

    let r = app.put_shift(S1, start.clone()).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let created = r.json();
    assert_eq!(created["id"], S1);
    assert_eq!(created["start_utc"], "2026-12-16T06:00:00Z");
    assert_eq!(created["end_utc"], Value::Null);
    assert_eq!(created["source"], "clock");
    assert_eq!(
        app.call("GET", "/api/shifts/open", None).await.json(),
        created
    );

    // Replaying the same PUT (offline queue) changes nothing and is not audited again.
    let audits = app.audit_count("shift").await;
    app.clock.0.fetch_add(60, Ordering::SeqCst);
    let r = app.put_shift(S1, start.clone()).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json(), created);
    assert_eq!(app.audit_count("shift").await, audits);

    // A second open shift is refused with the open shift's id.
    let r = app
        .put_shift(S2, shift(wp, "2026-12-16T07:00:00Z", None))
        .await;
    assert_eq!(r.status, 409, "{}", r.body);
    assert_eq!(r.json()["error"], "open_shift_exists");
    assert_eq!(r.json()["open_shift_id"], S1);

    // Stop: same id with an end. Then a late replay of the start does not reopen it.
    let mut stop = shift(wp, "2026-12-16T06:00:00Z", Some("2026-12-16T14:30:00Z"));
    stop["id"] = json!(S1);
    stop["break_minutes"] = json!(30);
    let r = app.put_shift(S1, stop).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let stopped = r.json();
    assert_eq!(stopped["end_utc"], "2026-12-16T14:30:00Z");
    assert_eq!(stopped["break_minutes"], 30);
    assert_ne!(stopped["updated_at"], created["updated_at"]);
    let r = app.put_shift(S1, start).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json(), stopped);
    let r = app.call("GET", "/api/shifts/open", None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.body, "null");

    // Now another shift may open.
    let r = app
        .put_shift(S2, shift(wp, "2026-12-16T22:00:00Z", None))
        .await;
    assert_eq!(r.status, 201);

    // The database index stays the last line of defence.
    let direct = sqlx::query(
        "INSERT INTO shift (id, workplace_id, start_utc, source) VALUES (?1, ?2, 1, 'manual')",
    )
    .bind(S3)
    .bind(wp)
    .execute(&app.pool)
    .await;
    common::assert_db_error(direct, "UNIQUE");
}

#[tokio::test]
async fn shift_validation() {
    let app = App::start().await;
    let wp = app.workplace().await;
    let ok = shift(wp, "2026-12-16T06:00:00Z", Some("2026-12-16T14:00:00Z"));

    let r = app.put_shift("NOT-A-UUID", ok.clone()).await;
    assert_eq!(r.json()["error"], "invalid_id");
    let r = app.put_shift(&S1.to_uppercase(), ok.clone()).await;
    assert_eq!(r.json()["error"], "invalid_id", "uppercase refused");

    for (patch, code) in [
        (json!({ "id": S2 }), "id_mismatch"),
        (json!({ "workplace_id": 999 }), "unknown_workplace"),
        (
            json!({ "start_utc": "2026-12-16 06:00" }),
            "invalid_instant",
        ),
        (
            json!({ "start_utc": "2026-12-16T06:00:00" }),
            "invalid_instant",
        ),
        (
            json!({ "start_utc": "1999-12-31T00:00:00Z" }),
            "invalid_instant",
        ),
        (
            json!({ "end_utc": "2026-12-16T06:00:00Z" }),
            "invalid_range",
        ),
        (
            json!({ "end_utc": "2026-12-18T06:00:01Z" }),
            "shift_too_long",
        ),
        (json!({ "break_minutes": 481 }), "break_too_long"),
        (json!({ "break_minutes": -1 }), "break_too_long"),
        (json!({ "note": "x".repeat(2001) }), "invalid_note"),
        (json!({ "source": "phone" }), "invalid_body"),
        (json!({ "pay_adjustment_bp": 0 }), "invalid_body"),
        (
            json!({ "updated_at": "2026-12-16T06:00:00Z" }),
            "invalid_body",
        ),
    ] {
        let mut body = ok.clone();
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        let r = app.put_shift(S1, body).await;
        assert_eq!(r.status, 422, "{patch}: {}", r.body);
        assert_eq!(r.json()["error"], code, "{patch}");
    }

    // Exactly 48 hours, a full-day break, an offset with milliseconds and a blank note.
    let mut body = ok;
    body["start_utc"] = json!("2026-12-16T08:00:00.123+02:00");
    body["end_utc"] = json!("2026-12-18T06:00:00Z");
    body["break_minutes"] = json!(1440);
    body["note"] = json!("   ");
    body["source"] = json!("manual");
    let r = app.put_shift(S1, body).await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.json()["start_utc"], "2026-12-16T06:00:00Z");
    assert_eq!(r.json()["note"], Value::Null);
    assert_eq!(r.json()["source"], "manual");
}

#[tokio::test]
async fn list_by_jerusalem_dates_edit_and_delete() {
    let app = App::start().await;
    let wp = app.workplace().await;
    // 2026-12-15T22:30Z is 00:30 on 16 December in Jerusalem (UTC+2).
    for (id, start, end) in [
        (S1, "2026-12-15T21:30:00Z", "2026-12-15T21:59:59Z"),
        (S2, "2026-12-15T22:30:00Z", "2026-12-16T06:00:00Z"),
        (S3, "2026-12-16T21:59:00Z", "2026-12-17T05:00:00Z"),
    ] {
        let mut body = shift(wp, start, Some(end));
        body["source"] = json!("manual");
        body["note"] = json!("night");
        let r = app.put_shift(id, body).await;
        assert_eq!(r.status, 201, "{}", r.body);
    }
    let r = app
        .call("GET", "/api/shifts?from=2026-12-16&to=2026-12-16", None)
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(ids(&r.json()), [S2, S3]);
    let r = app
        .call("GET", "/api/shifts?to=2026-12-15&from=2026-12-01", None)
        .await;
    assert_eq!(ids(&r.json()), [S1]);
    // Ranges may cross months and years.
    let r = app
        .call("GET", "/api/shifts?from=2026-11-20&to=2027-01-10", None)
        .await;
    assert_eq!(ids(&r.json()), [S1, S2, S3]);

    // Edit: move S3 to the next day.
    let mut body = shift(wp, "2026-12-17T06:00:00Z", Some("2026-12-17T10:00:00Z"));
    body["source"] = json!("manual");
    let r = app.put_shift(S3, body).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["note"], Value::Null);
    let r = app
        .call("GET", "/api/shifts?from=2026-12-16&to=2026-12-16", None)
        .await;
    assert_eq!(ids(&r.json()), [S2]);

    // Delete is idempotent, soft, and a later PUT replay cannot resurrect the shift.
    for _ in 0..2 {
        let r = app.call("DELETE", &format!("/api/shifts/{S2}"), None).await;
        assert_eq!(r.status, 204);
    }
    let r = app
        .call(
            "DELETE",
            "/api/shifts/99999999-9999-4999-8999-999999999999",
            None,
        )
        .await;
    assert_eq!(r.status, 204, "never-synced id");
    let r = app
        .put_shift(S2, shift(wp, "2026-12-15T22:30:00Z", None))
        .await;
    assert_eq!(r.status, 410);
    assert_eq!(r.json()["error"], "shift_deleted");
    let r = app
        .call("GET", "/api/shifts?from=2026-12-01&to=2026-12-31", None)
        .await;
    assert_eq!(ids(&r.json()), [S1, S3]);
    let kept: i64 = sqlx::query_scalar("SELECT count(*) FROM shift WHERE deleted_at IS NOT NULL")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(kept, 1);
    // 3 creates, 1 update, 1 delete.
    assert_eq!(app.audit_count("shift").await, 5);

    for q in [
        "",
        "?from=2026-12-01",
        "?from=2026-12-31&to=2026-12-01",
        "?from=2026-01-01&to=2027-12-31",
        "?from=2026-12-1&to=2026-12-31",
    ] {
        let r = app.call("GET", &format!("/api/shifts{q}"), None).await;
        assert_eq!(r.status, 422, "{q}");
        assert_eq!(r.json()["error"], "invalid_query");
    }
}

#[tokio::test]
async fn holidays() {
    let app = App::start().await;
    let r = app.call("GET", "/api/holidays?year=2026", None).await;
    assert_eq!(r.status, 200);
    let all = r.json();
    let all = all.as_array().unwrap();
    assert!(
        all.iter()
            .all(|h| h["date"].as_str().unwrap().starts_with("2026-"))
    );
    let independence = all
        .iter()
        .find(|h| h["key"] == "yom_haatzmaut")
        .expect("independence day");
    assert_eq!(independence["date"], "2026-04-22");
    assert_eq!(independence["kind"], "rest_day");
    assert!(
        independence["name_he"]
            .as_str()
            .unwrap()
            .contains("העצמאות")
    );

    let r = app
        .call("GET", "/api/holidays?from=2026-09-11&to=2026-09-13", None)
        .await;
    let days: Vec<(String, String)> = r
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|h| {
            (
                h["date"].as_str().unwrap().into(),
                h["kind"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        days,
        [
            ("2026-09-11".into(), "eve".into()),
            ("2026-09-12".into(), "rest_day".into()),
            ("2026-09-13".into(), "rest_day".into()),
        ]
    );
    assert_eq!(
        app.call("GET", "/api/holidays?year=2030", None)
            .await
            .json(),
        json!([])
    );
    for q in ["", "?year=20x6", "?from=2026-01-01"] {
        let r = app.call("GET", &format!("/api/holidays{q}"), None).await;
        assert_eq!(r.status, 422, "{q}");
    }
}

fn overtime_sum(wp: &Value) -> i64 {
    wp["overtime_minutes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["minutes"].as_i64().unwrap())
        .sum()
}

#[tokio::test]
async fn totals_come_from_the_rules_engine() {
    let app = App::start().await;
    let wp = app.workplace().await;
    let rate = 5_000; // 50.00 shekels an hour
    let r = app
        .call(
            "POST",
            &format!("/api/workplaces/{wp}/rates"),
            Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": rate })),
        )
        .await;
    assert_eq!(r.status, 201);
    // A second workplace with no rate (warning), and an archived one with no work (hidden).
    let no_rate = app.workplace().await;
    let archived = app.workplace().await;
    app.call("POST", &format!("/api/workplaces/{archived}/archive"), None)
        .await;

    // Monday 14 Dec 2026, 08:00-15:00 local: 7 hours, within any day standard.
    let r = app
        .put_shift(
            S1,
            shift(wp, "2026-12-14T06:00:00Z", Some("2026-12-14T13:00:00Z")),
        )
        .await;
    assert_eq!(r.status, 201);
    // Tuesday, 08:00-20:00 local with a 30-minute break: 690 minutes, some overtime.
    let mut long = shift(wp, "2026-12-15T06:00:00Z", Some("2026-12-15T18:00:00Z"));
    long["break_minutes"] = json!(30);
    assert_eq!(app.put_shift(S2, long).await.status, 201);
    // November: outside the month. The open shift: skipped.
    let nov = shift(wp, "2026-11-30T06:00:00Z", Some("2026-11-30T10:00:00Z"));
    assert_eq!(app.put_shift(S3, nov).await.status, 201);
    let other = shift(
        no_rate,
        "2026-12-16T06:00:00Z",
        Some("2026-12-16T08:00:00Z"),
    );
    assert_eq!(app.put_shift(S4, other).await.status, 201);
    let open = shift(wp, "2026-12-20T06:00:00Z", None);
    assert_eq!(app.put_shift(S5, open).await.status, 201);

    let r = app.call("GET", "/api/totals?month=2026-12", None).await;
    assert_eq!(r.status, 200, "{}", r.body);
    let t = r.json();
    assert_eq!(t["month"], "2026-12");
    assert_eq!(t["from"], "2026-12-01");
    assert_eq!(t["to"], "2026-12-31");
    assert!(t["params_version"].is_string());
    assert!(t["unverified_params"].is_array());
    let wps = t["workplaces"].as_array().unwrap();
    assert_eq!(wps.len(), 2, "archived workplace without work is hidden");
    let main = &wps[0];
    assert_eq!(main["workplace_id"], wp);
    assert_eq!(main["worked_minutes"], 420 + 690);
    assert_eq!(
        main["regular_minutes"].as_i64().unwrap() + overtime_sum(main),
        420 + 690
    );
    assert!(overtime_sum(main) > 0, "the long day has overtime");
    assert!(
        main["overtime_minutes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|b| b["kind"] != "regular" && b["rate_bp"].as_u64().unwrap() > 10_000)
    );
    let gross = main["gross_agorot"].as_i64().unwrap();
    assert!(gross > (420 + 690) * rate / 60, "overtime pays extra");
    let days = main["days"].as_array().unwrap();
    assert_eq!(days.len(), 2);
    assert_eq!(days[0]["date"], "2026-12-14");
    assert_eq!(days[0]["worked_minutes"], 420);
    assert_eq!(days[0]["gross_agorot"], 7 * rate);
    assert_eq!(days[0]["hourly_rate_agorot"], rate);
    let weeks = main["weeks"].as_array().unwrap();
    assert_eq!(weeks.len(), 1);
    assert_eq!(weeks[0]["week_start"], "2026-12-13", "Sunday-first week");
    assert_eq!(weeks[0]["gross_agorot"], gross);

    assert_eq!(wps[1]["workplace_id"], no_rate);
    assert_eq!(wps[1]["worked_minutes"], 120);
    assert_eq!(wps[1]["gross_agorot"], 0);
    assert!(
        t["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["kind"] == "missing_rate" && w["workplace_id"] == no_rate)
    );
    assert_eq!(t["combined"]["worked_minutes"], 420 + 690 + 120);
    assert_eq!(t["combined"]["gross_agorot"], gross);
    assert_eq!(
        t["combined"]["weeks"],
        json!([{ "week_start": "2026-12-13", "worked_minutes": 420 + 690 + 120, "gross_agorot": gross }])
    );

    // A from/to period gives the same figures for the same days.
    let r = app
        .call("GET", "/api/totals?from=2026-12-14&to=2026-12-14", None)
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json()["month"], Value::Null);
    assert_eq!(r.json()["combined"]["gross_agorot"], 7 * rate);

    // Workplace pay rules reach the engine: a flat 200 % overtime tier.
    let mut body = wp_body();
    body["pay_rules"] =
        json!([{ "kind": "daily_overtime", "after_minutes": 0, "percent_bp": 20_000 }]);
    let r = app
        .call("PUT", &format!("/api/workplaces/{wp}"), Some(body))
        .await;
    assert_eq!(r.status, 200);
    let t = app
        .call("GET", "/api/totals?month=2026-12", None)
        .await
        .json();
    let main = &t["workplaces"][0];
    assert!(
        main["overtime_minutes"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|b| b["kind"] == "overtime")
            .all(|b| b["rate_bp"] == 20_000)
    );
    assert!(main["gross_agorot"].as_i64().unwrap() > gross);

    for q in [
        "",
        "?month=2026-13",
        "?month=2026-1",
        "?month=december",
        "?from=2026-12-31&to=2026-12-01",
        "?from=2026-01-01&to=2027-06-01",
    ] {
        let r = app.call("GET", &format!("/api/totals{q}"), None).await;
        assert_eq!(r.status, 422, "{q}: {}", r.body);
        assert_eq!(r.json()["error"], "invalid_query");
    }
}

/// Contract terms (owner decision 2026-12-16): rest window Friday 16:00 -> Sunday 04:00,
/// rest overtime 175 % then 200 %, eight-hour Friday, every hour counts towards the week.
#[tokio::test]
async fn contract_terms_reach_the_engine() {
    let app = App::start().await;
    let mut body = wp_body();
    body["rest_window"] =
        json!({ "start_day": 5, "start_minute": 960, "end_day": 0, "end_minute": 240 });
    body["daily_standard_before_rest_minutes"] = json!(480);
    body["weekly_counts_all_hours"] = json!(true);
    body["pay_rules"] = json!([
        { "kind": "rest_overtime", "after_minutes": 0, "percent_bp": 17_500 },
        { "kind": "rest_overtime", "after_minutes": 120, "percent_bp": 20_000 },
    ]);
    let r = app
        .call("POST", "/api/workplaces", Some(body.clone()))
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    let created = r.json();
    let wp = created["id"].as_i64().unwrap();
    assert_eq!(created["rest_window"]["start_day"], 5);
    assert_eq!(created["rest_window"]["end_minute"], 240);
    assert_eq!(created["daily_standard_before_rest_minutes"], 480);
    assert_eq!(created["weekly_counts_all_hours"], true);
    assert_eq!(
        created["night_day_standard_minutes"],
        serde_json::Value::Null
    );
    assert_eq!(created["pay_rules"].as_array().unwrap().len(), 2);

    // PUT without the contract fields keeps them; a bad window or tier order is refused.
    let r = app
        .call("PUT", &format!("/api/workplaces/{wp}"), Some(wp_body()))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let kept = r.json();
    assert_eq!(kept["rest_window"], created["rest_window"]);
    assert_eq!(kept["daily_standard_before_rest_minutes"], 480);
    assert_eq!(kept["weekly_counts_all_hours"], true);
    assert_eq!(kept["pay_rules"], created["pay_rules"]);
    let mut bad = wp_body();
    bad["rest_window"] =
        json!({ "start_day": 5, "start_minute": 960, "end_day": 5, "end_minute": 960 });
    let r = app
        .call("PUT", &format!("/api/workplaces/{wp}"), Some(bad))
        .await;
    assert_eq!(r.status, 422);
    assert_eq!(r.json()["error"], "invalid_rest_window");
    let mut bad = wp_body();
    bad["pay_rules"] =
        json!([{ "kind": "rest_overtime", "after_minutes": 60, "percent_bp": 17_500 }]);
    let r = app
        .call("PUT", &format!("/api/workplaces/{wp}"), Some(bad))
        .await;
    assert_eq!(r.status, 422);
    assert_eq!(r.json()["error"], "invalid_pay_rule");

    let r = app
        .call(
            "POST",
            &format!("/api/workplaces/{wp}/rates"),
            Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": 6_000 })),
        )
        .await;
    assert_eq!(r.status, 201);
    // Friday 9 Jan 2026, 07:00-19:00 Asia/Jerusalem (UTC+2).
    let r = app
        .put_shift(
            S1,
            shift(wp, "2026-01-09T05:00:00Z", Some("2026-01-09T17:00:00Z")),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);

    let r = app
        .call("GET", "/api/totals?from=2026-01-04&to=2026-01-10", None)
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let t = r.json();
    let main = &t["workplaces"][0];
    assert_eq!(main["workplace_id"], wp);
    assert_eq!(main["worked_minutes"], 720);
    assert_eq!(main["regular_minutes"], 480);
    assert_eq!(
        main["overtime_minutes"],
        json!([
            { "kind": "overtime", "rate_bp": 12_500, "minutes": 60 },
            { "kind": "rest_day_overtime", "rate_bp": 17_500, "minutes": 60 },
            { "kind": "rest_day_overtime", "rate_bp": 20_000, "minutes": 120 },
        ])
    );
    assert_eq!(main["gross_agorot"], 90_000);
}
