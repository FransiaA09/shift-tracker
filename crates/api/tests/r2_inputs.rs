//! T3.2 inputs of the net estimate (tax profile, workplace tax flags, travel history, bonuses)
//! over a real socket with a temporary SQLite file.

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
        let state = AppState::with_clock(pool.clone(), clock).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(server::serve(listener, state, std::future::pending()));
        let mut app = Self {
            addr,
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

const S1: &str = "3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b";

fn bonus(wp: i64, month: &str, amount: i64) -> Value {
    json!({ "workplace_id": wp, "month": month, "amount_agorot": amount })
}

#[tokio::test]
async fn new_routes_need_a_session() {
    let app = App::start().await;
    for (method, path) in [
        ("GET", "/api/tax-profile"),
        ("GET", "/api/tax-profile/2026"),
        ("PUT", "/api/tax-profile/2026"),
        ("GET", "/api/workplaces/1/travel"),
        ("POST", "/api/workplaces/1/travel"),
        ("PATCH", "/api/workplaces/1/travel/2026-01-01"),
        ("DELETE", "/api/workplaces/1/travel/2026-01-01"),
        ("GET", "/api/bonuses"),
        ("POST", "/api/bonuses"),
        ("PUT", "/api/bonuses/1"),
        ("DELETE", "/api/bonuses/1"),
    ] {
        let (r, _) = app.raw(method, path, false, None).await;
        assert_eq!(r.status, 401, "{method} {path}");
        assert_eq!(r.json()["error"], "unauthenticated");
    }
}

#[tokio::test]
async fn tax_profile_per_year() {
    let app = App::start().await;
    let r = app.call("GET", "/api/tax-profile/2026", None).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(
        r.json(),
        json!({ "tax_year": 2026, "credit_points_hundredths": null })
    );
    assert_eq!(
        app.call("GET", "/api/tax-profile", None).await.json(),
        json!([])
    );

    for _ in 0..2 {
        let r = app
            .call(
                "PUT",
                "/api/tax-profile/2026",
                Some(json!({ "credit_points_hundredths": 225 })),
            )
            .await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(r.json()["credit_points_hundredths"], 225);
    }
    assert_eq!(
        app.audit_count("tax_profile").await,
        1,
        "unchanged PUT is not audited"
    );
    let r = app
        .call(
            "PUT",
            "/api/tax-profile/2027",
            Some(json!({ "credit_points_hundredths": 275 })),
        )
        .await;
    assert_eq!(r.status, 200);
    let r = app
        .call(
            "PUT",
            "/api/tax-profile/2026",
            Some(json!({ "credit_points_hundredths": 250 })),
        )
        .await;
    assert_eq!(r.status, 200);
    assert_eq!(app.audit_count("tax_profile").await, 3);
    assert_eq!(
        app.call("GET", "/api/tax-profile", None).await.json(),
        json!([
            { "tax_year": 2026, "credit_points_hundredths": 250 },
            { "tax_year": 2027, "credit_points_hundredths": 275 },
        ])
    );

    for (body, code) in [
        (
            json!({ "credit_points_hundredths": -1 }),
            "invalid_credit_points",
        ),
        (
            json!({ "credit_points_hundredths": 10_001 }),
            "invalid_credit_points",
        ),
        (json!({ "credit_points_hundredths": 2.25 }), "invalid_body"),
        (
            json!({ "credit_points_hundredths": 225, "x": 1 }),
            "invalid_body",
        ),
    ] {
        let r = app
            .call("PUT", "/api/tax-profile/2026", Some(body.clone()))
            .await;
        assert_eq!(r.status, 422, "{body}");
        assert_eq!(r.json()["error"], code, "{body}");
    }
    for year in ["1999", "2101", "26", "abcd", "02026"] {
        let r = app
            .call("GET", &format!("/api/tax-profile/{year}"), None)
            .await;
        assert_eq!(r.status, 404, "{year}");
    }
}

#[tokio::test]
async fn workplace_tax_flags() {
    let app = App::start().await;
    let a = app.workplace().await;
    let r = app.call("GET", "/api/workplaces", None).await;
    let wp = &r.json()[0];
    assert_eq!(wp["shift_work_credit_enabled"], false);
    assert_eq!(wp["main_employer"], false);
    assert_eq!(wp["ni_enabled"], true);

    let mut body = wp_body();
    body["main_employer"] = json!(true);
    body["shift_work_credit_enabled"] = json!(true);
    let r = app.call("POST", "/api/workplaces", Some(body)).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let b = r.json()["id"].as_i64().unwrap();
    assert_eq!(r.json()["main_employer"], true);
    assert_eq!(r.json()["shift_work_credit_enabled"], true);

    // Making A the main employer clears B; absent flags keep their value.
    let mut body = wp_body();
    body["main_employer"] = json!(true);
    body["ni_enabled"] = json!(false);
    body["health_enabled"] = json!(false);
    let r = app
        .call("PUT", &format!("/api/workplaces/{a}"), Some(body))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["main_employer"], true);
    assert_eq!(r.json()["ni_enabled"], false);
    assert_eq!(r.json()["health_enabled"], false);
    let all = app.call("GET", "/api/workplaces", None).await.json();
    let b_now = all
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["id"] == b)
        .unwrap();
    assert_eq!(b_now["main_employer"], false);
    assert_eq!(b_now["shift_work_credit_enabled"], true);
    let r = app
        .call("PUT", &format!("/api/workplaces/{b}"), Some(wp_body()))
        .await;
    assert_eq!(r.json()["shift_work_credit_enabled"], true, "absent = keep");

    // The database refuses two main employers.
    let err = sqlx::query("UPDATE workplace SET tax_main_employer = 1")
        .execute(&app.pool)
        .await;
    assert!(err.is_err(), "partial unique index");

    let mut body = wp_body();
    body["main_employer"] = json!("yes");
    let r = app.call("POST", "/api/workplaces", Some(body)).await;
    assert_eq!(r.json()["error"], "invalid_body");
}

#[tokio::test]
async fn travel_amount_history() {
    let app = App::start().await;
    // Created with 225.00 a month: the history starts at start_date (2025-03-01).
    let wp = app.workplace().await;
    let path = format!("/api/workplaces/{wp}/travel");
    let r = app.call("GET", &path, None).await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(
        r.json(),
        json!([{ "effective_from": "2025-03-01", "monthly_amount_agorot": 22_500 }])
    );

    // A future change does not affect today's amount (today = 2027-01-15).
    let r = app
        .call(
            "POST",
            &path,
            Some(json!({ "effective_from": "2027-02-01", "monthly_amount_agorot": 30_000 })),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    assert_eq!(r.json()["travel_monthly_agorot"], 22_500);
    let before = app.audit_count("travel_history").await;
    let r = app
        .call(
            "POST",
            &path,
            Some(json!({ "effective_from": "2027-02-01", "monthly_amount_agorot": 30_000 })),
        )
        .await;
    assert_eq!(r.status, 201, "idempotent");
    assert_eq!(
        app.audit_count("travel_history").await,
        before,
        "no change, no audit"
    );

    // A changed amount in the workplace form goes in from the first of the current month.
    let mut body = wp_body();
    body["travel_monthly_agorot"] = json!(25_000);
    let r = app
        .call("PUT", &format!("/api/workplaces/{wp}"), Some(body))
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["travel_monthly_agorot"], 25_000);
    // Absent amount keeps the history as is.
    let mut body = wp_body();
    body.as_object_mut()
        .unwrap()
        .remove("travel_monthly_agorot");
    let r = app
        .call("PUT", &format!("/api/workplaces/{wp}"), Some(body))
        .await;
    assert_eq!(r.json()["travel_monthly_agorot"], 25_000);
    assert_eq!(
        app.call("GET", &path, None).await.json(),
        json!([
            { "effective_from": "2025-03-01", "monthly_amount_agorot": 22_500 },
            { "effective_from": "2027-01-01", "monthly_amount_agorot": 25_000 },
            { "effective_from": "2027-02-01", "monthly_amount_agorot": 30_000 },
        ])
    );

    // PATCH and DELETE by date.
    let r = app
        .call(
            "PATCH",
            &format!("{path}/2027-01-01"),
            Some(json!({ "monthly_amount_agorot": 0 })),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    assert_eq!(r.json()["travel_monthly_agorot"], 0, "zero stops travel");
    let r = app
        .call(
            "PATCH",
            &format!("{path}/2026-06-01"),
            Some(json!({ "monthly_amount_agorot": 1 })),
        )
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "travel_not_found");
    let r = app
        .call("DELETE", &format!("{path}/2027-01-01"), None)
        .await;
    assert_eq!(r.status, 204);
    let r = app
        .call("DELETE", &format!("{path}/2027-01-01"), None)
        .await;
    assert_eq!(r.status, 404);
    let wp_now = app.call("GET", "/api/workplaces", None).await.json();
    assert_eq!(wp_now[0]["travel_monthly_agorot"], 22_500);

    for (body, code) in [
        (
            json!({ "effective_from": "2027-02-30", "monthly_amount_agorot": 1 }),
            "invalid_date",
        ),
        (
            json!({ "effective_from": "2027-02-01", "monthly_amount_agorot": -1 }),
            "invalid_amount",
        ),
        (
            json!({ "effective_from": "2027-02-01", "monthly_amount_agorot": 1.5 }),
            "invalid_body",
        ),
    ] {
        let r = app.call("POST", &path, Some(body.clone())).await;
        assert_eq!(r.status, 422, "{body}");
        assert_eq!(r.json()["error"], code, "{body}");
    }
    let r = app.call("GET", "/api/workplaces/999/travel", None).await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "workplace_not_found");
}

#[tokio::test]
async fn bonuses_crud() {
    let app = App::start().await;
    let a = app.workplace().await;
    let b = app.workplace().await;

    let mut body = bonus(a, "2026-12", 100_000);
    body["paid_on"] = json!("2026-12-10");
    body["note"] = json!("  ");
    let r = app.call("POST", "/api/bonuses", Some(body)).await;
    assert_eq!(r.status, 201, "{}", r.body);
    let first = r.json();
    let id = first["id"].as_i64().unwrap();
    assert_eq!(
        first,
        json!({ "id": id, "workplace_id": a, "month": "2026-12", "paid_on": "2026-12-10",
                "amount_agorot": 100_000, "note": null })
    );
    let r = app
        .call("POST", "/api/bonuses", Some(bonus(b, "2027-01", 5_000)))
        .await;
    assert_eq!(r.status, 201);
    let other = r.json()["id"].as_i64().unwrap();

    let list = |q: &'static str| {
        let app = &app;
        async move {
            let r = app.call("GET", &format!("/api/bonuses{q}"), None).await;
            assert_eq!(r.status, 200, "{q}: {}", r.body);
            r.json()
                .as_array()
                .unwrap()
                .iter()
                .map(|b| b["id"].as_i64().unwrap())
                .collect::<Vec<_>>()
        }
    };
    assert_eq!(list("").await, vec![id, other]);
    assert_eq!(list("?month=2026-12").await, vec![id]);
    assert_eq!(list("?year=2027").await, vec![other]);
    assert_eq!(
        list(&*format!("?workplace_id={b}").leak()).await,
        vec![other]
    );

    // Edit: idempotent full replace, audited once.
    let mut edit = bonus(b, "2026-11", 120_000);
    edit["note"] = json!("year-end");
    for _ in 0..2 {
        let r = app
            .call("PUT", &format!("/api/bonuses/{id}"), Some(edit.clone()))
            .await;
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(r.json()["note"], "year-end");
        assert_eq!(r.json()["paid_on"], Value::Null);
    }
    assert_eq!(app.audit_count("bonus").await, 3, "2 creates + 1 update");

    for (patch, code) in [
        (json!({ "month": "2026-13" }), "invalid_month"),
        (json!({ "month": "2026-1" }), "invalid_month"),
        (json!({ "paid_on": "2026-11-01" }), "invalid_date"),
        (json!({ "amount_agorot": 0 }), "invalid_amount"),
        (json!({ "amount_agorot": 12.5 }), "invalid_body"),
        (json!({ "workplace_id": 999 }), "unknown_workplace"),
        (json!({ "note": "x".repeat(2001) }), "invalid_note"),
        (json!({ "extra": true }), "invalid_body"),
    ] {
        let mut body = bonus(a, "2026-12", 1);
        for (k, v) in patch.as_object().unwrap() {
            body[k] = v.clone();
        }
        let r = app.call("POST", "/api/bonuses", Some(body)).await;
        assert_eq!(r.status, 422, "{patch}: {}", r.body);
        assert_eq!(r.json()["error"], code, "{patch}");
    }
    let r = app
        .call("PUT", "/api/bonuses/999", Some(bonus(a, "2026-12", 1)))
        .await;
    assert_eq!(r.status, 404);
    assert_eq!(r.json()["error"], "bonus_not_found");

    // Delete: soft, idempotent; a deleted bonus cannot be edited.
    for _ in 0..2 {
        let r = app
            .call("DELETE", &format!("/api/bonuses/{id}"), None)
            .await;
        assert_eq!(r.status, 204);
    }
    assert_eq!(app.audit_count("bonus").await, 4);
    assert_eq!(list("").await, vec![other]);
    let r = app
        .call("PUT", &format!("/api/bonuses/{id}"), Some(edit))
        .await;
    assert_eq!(r.status, 404);
    let r = app.call("DELETE", "/api/bonuses/999", None).await;
    assert_eq!(r.status, 404);
    let r = app.call("GET", "/api/bonuses?month=2026-13", None).await;
    assert_eq!(r.json()["error"], "invalid_query");
}

#[tokio::test]
async fn totals_show_bonuses_as_a_separate_line() {
    let app = App::start().await;
    let wp = app.workplace().await;
    let r = app
        .call(
            "POST",
            &format!("/api/workplaces/{wp}/rates"),
            Some(json!({ "effective_from": "2026-01-01", "hourly_rate_agorot": 5_000 })),
        )
        .await;
    assert_eq!(r.status, 201);
    // Monday 14 Dec 2026, 08:00-15:00 local: 7 regular hours = 350.00.
    let r = app
        .put_shift(
            S1,
            json!({ "workplace_id": wp, "start_utc": "2026-12-14T06:00:00Z",
                    "end_utc": "2026-12-14T13:00:00Z", "break_minutes": 0,
                    "source": "clock", "note": null }),
        )
        .await;
    assert_eq!(r.status, 201, "{}", r.body);
    // An archived workplace with only a bonus still appears.
    let archived = app.workplace().await;
    for (w, month, amount) in [
        (wp, "2026-12", 100_000),
        (wp, "2026-12", 2_550),
        (wp, "2026-11", 7_000),
        (archived, "2026-12", 1_000),
    ] {
        let r = app
            .call("POST", "/api/bonuses", Some(bonus(w, month, amount)))
            .await;
        assert_eq!(r.status, 201);
    }
    let r = app
        .call("DELETE", &format!("/api/bonuses/{}", 2), None)
        .await;
    assert_eq!(r.status, 204, "deleted bonuses do not count");
    app.call("POST", &format!("/api/workplaces/{archived}/archive"), None)
        .await;

    let t = app
        .call("GET", "/api/totals?month=2026-12", None)
        .await
        .json();
    let wps = t["workplaces"].as_array().unwrap();
    assert_eq!(wps.len(), 2, "{t}");
    assert_eq!(wps[0]["gross_agorot"], 35_000, "gross stays wages only");
    assert_eq!(wps[0]["bonus_agorot"], 100_000);
    assert_eq!(wps[1]["workplace_id"], archived);
    assert_eq!(wps[1]["bonus_agorot"], 1_000);
    assert_eq!(t["combined"]["gross_agorot"], 35_000);
    assert_eq!(t["combined"]["bonus_agorot"], 101_000);

    // from/to counts only months wholly inside the range: a week never shows a bonus twice.
    let t = app
        .call("GET", "/api/totals?from=2026-12-13&to=2026-12-19", None)
        .await
        .json();
    assert_eq!(t["combined"]["bonus_agorot"], 0);
    let t = app
        .call("GET", "/api/totals?from=2026-11-01&to=2026-12-31", None)
        .await
        .json();
    assert_eq!(t["combined"]["bonus_agorot"], 108_000);
    let t = app
        .call("GET", "/api/totals?from=2026-11-02&to=2026-12-31", None)
        .await
        .json();
    assert_eq!(t["combined"]["bonus_agorot"], 101_000);
    let t = app
        .call("GET", "/api/totals?from=2026-11-01&to=2026-12-30", None)
        .await
        .json();
    assert_eq!(t["combined"]["bonus_agorot"], 7_000);
}
