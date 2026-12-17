//! `GET /api/estimate` and `GET /api/estimate/year` (T3.2–T3.4) over a real socket with a
//! temporary SQLite file. Figures come from `crates/rules`; these tests check the wiring of the
//! stored inputs and one hand-checked month.

// Scenario tests read top to bottom; splitting them would hide the sequence.
#![allow(clippy::too_many_lines)]
// Short names (workplace a/b, estimate e, combined c) keep the figures readable.
#![allow(clippy::many_single_char_names)]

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
    body: String,
}

impl Resp {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body).unwrap_or_else(|_| panic!("json body: {}", self.body))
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
        let (r, cookie) = app
            .raw(
                "POST",
                "/api/auth/login",
                false,
                Some(json!({ "username": USER, "password": PASSWORD })),
            )
            .await;
        assert_eq!(r.status, 204, "{}", r.body);
        app.cookie = cookie.expect("session cookie");
        app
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

    async fn ok(&self, method: &str, path: &str, body: Option<Value>) -> Value {
        let r = self.call(method, path, body).await;
        assert!(
            (200..300).contains(&r.status),
            "{method} {path}: {} {}",
            r.status,
            r.body
        );
        if r.body.is_empty() {
            Value::Null
        } else {
            r.json()
        }
    }

    /// A workplace with its rate from 2026-01-01; travel off unless `travel` is given.
    async fn workplace(&self, rate: i64, travel: Option<i64>, main: bool) -> i64 {
        let wp = self
            .ok(
                "POST",
                "/api/workplaces",
                Some(json!({
                    "name": "Place",
                    "colour": "#123456",
                    "schedule_type": "shift_based",
                    "week_days": 6,
                    "start_date": "2026-01-01",
                    "daily_standard_minutes": null,
                    "travel_enabled": travel.is_some(),
                    "travel_monthly_agorot": travel.unwrap_or(0),
                    "ni_enabled": true,
                    "health_enabled": true,
                    "main_employer": main,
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

    async fn shift(&self, id: &str, wp: i64, start: &str, end: &str) {
        self.ok(
            "PUT",
            &format!("/api/shifts/{id}"),
            Some(
                json!({ "workplace_id": wp, "start_utc": start, "end_utc": end,
                         "break_minutes": 0, "source": "manual", "note": null }),
            ),
        )
        .await;
    }

    async fn bonus(&self, wp: i64, month: &str, amount: i64) {
        self.ok(
            "POST",
            "/api/bonuses",
            Some(json!({ "workplace_id": wp, "month": month, "amount_agorot": amount })),
        )
        .await;
    }

    async fn points(&self, year: i64, hundredths: i64) {
        self.ok(
            "PUT",
            &format!("/api/tax-profile/{year}"),
            Some(json!({ "credit_points_hundredths": hundredths })),
        )
        .await;
    }
}

const S1: &str = "3f2b8c1e-9a4d-4e6f-8b7a-1c2d3e4f5a6b";
const S2: &str = "4a3b2c1d-0e9f-4a8b-9c7d-6e5f4a3b2c1d";

/// Tuesday 10 Nov 2026, 08:00-15:00 local: 7 regular hours.
const NOV_START: &str = "2026-11-10T06:00:00Z";
const NOV_END: &str = "2026-11-10T13:00:00Z";

fn sum(lines: &Value, field: &str) -> i64 {
    lines
        .as_array()
        .unwrap()
        .iter()
        .map(|l| l[field].as_i64().unwrap())
        .sum()
}

#[tokio::test]
async fn estimate_routes_need_a_session() {
    let app = App::start().await;
    for path in [
        "/api/estimate?month=2026-11",
        "/api/estimate/year?year=2026",
    ] {
        let (r, _) = app.raw("GET", path, false, None).await;
        assert_eq!(r.status, 401, "{path}");
    }
}

#[tokio::test]
async fn bad_queries_are_refused() {
    let app = App::start().await;
    for path in [
        "/api/estimate",
        "/api/estimate?month=2026-13",
        "/api/estimate?month=2026-1",
        "/api/estimate?month=1999-12",
        "/api/estimate/year",
        "/api/estimate/year?year=26",
        "/api/estimate/year?year=2028", // after the current year (clock: Jan 2027)
        "/api/estimate/year?year=1999",
    ] {
        let r = app.call("GET", path, None).await;
        assert_eq!(r.status, 422, "{path}: {}", r.body);
        assert_eq!(r.json()["error"], "invalid_query", "{path}");
    }
}

/// The hand-checked month (docs: two workplaces 8,800 + 4,200 gross, 2.25 points, every box
/// checked, no travel): combined income tax 1,171.50, BL 450.90, health 522.66, net 10,854.94.
#[tokio::test]
async fn hand_checked_month_combined() {
    let app = App::start().await;
    let a = app.workplace(10_000, None, false).await;
    let b = app.workplace(5_000, None, false).await;
    app.shift(S1, a, NOV_START, NOV_END).await; // 7 h x 100.00 = 700.00 from hours
    let totals = app.ok("GET", "/api/totals?month=2026-11", None).await;
    let hours_a = totals["workplaces"][0]["gross_agorot"].as_i64().unwrap();
    assert_eq!(hours_a, 70_000);
    app.bonus(a, "2026-11", 880_000 - hours_a).await;
    app.bonus(b, "2026-11", 420_000).await;
    app.points(2026, 225).await;

    let e = app.ok("GET", "/api/estimate?month=2026-11", None).await;
    assert_eq!(e["month"], "2026-11");
    assert_eq!(e["tax_year"], 2026);
    assert_eq!(e["credit_points_hundredths"], 225);
    assert_eq!(e["missing_inputs"], json!([]));
    assert_ne!(e["params_version"].as_str().unwrap(), "");
    assert!(e["unverified_params"].is_array());

    let inputs = e["inputs"].as_array().unwrap();
    assert_eq!(inputs.len(), 2);
    assert_eq!(inputs[0]["workplace_id"], a);
    assert_eq!(inputs[0]["hours_gross"], 70_000);
    assert_eq!(inputs[0]["bonuses"], 810_000);
    assert_eq!(inputs[0]["work_days"], 1);
    assert_eq!(inputs[0]["travel_amount"], 0);
    assert_eq!(inputs[1]["workplace_id"], b);
    assert_eq!(inputs[1]["hours_gross"], 0);
    assert_eq!(inputs[1]["work_days"], 0);

    let c = &e["combined_estimate"];
    assert_eq!(c["model"], "combined");
    assert_eq!(c["gross"], 1_300_000);
    assert_eq!(c["income_tax"], 117_150);
    assert_eq!(c["national_insurance"], 45_090);
    assert_eq!(c["health_tax"], 52_266);
    assert_eq!(c["net"], 1_085_494);
    // The lines split back to the workplaces sum exactly to the totals.
    for field in [
        "gross",
        "income_tax",
        "national_insurance",
        "health_tax",
        "net",
    ] {
        assert_eq!(
            sum(&c["workplaces"], field),
            c[field].as_i64().unwrap(),
            "{field}"
        );
    }
    // No main employer: no comparison view.
    assert!(e["per_employer_estimate"].is_null());
    assert!(e["per_employer_setup"].is_null());

    // The year view's November is the same month; the annual estimate compares its sum.
    let y = app.ok("GET", "/api/estimate/year?year=2026", None).await;
    let months = y["months"].as_array().unwrap();
    assert_eq!(months.len(), 12);
    assert_eq!(months[10]["month"], "2026-11");
    assert_eq!(months[10]["income_tax"], 117_150);
    assert_eq!(months[10]["net"], 1_085_494);
    assert_eq!(months[0]["gross"], 0);
    let annual = &y["annual_estimate"];
    assert_eq!(annual["months"], 12);
    assert_eq!(annual["withheld"], sum(&y["months"], "income_tax"));
    assert_eq!(
        annual["liability"]["taxable_income"],
        sum(&y["months"], "taxable_income")
    );
    let diff = annual["liability"]["estimated_tax"].as_i64().unwrap()
        - annual["withheld"].as_i64().unwrap();
    assert_eq!(annual["difference"], diff);
    // One month of income with a full year's credit: the annual liability is lower.
    assert_eq!(annual["outcome"], "expected_refund");

    // The current year runs to the current month only (clock: January 2027).
    app.points(2027, 225).await;
    let y = app.ok("GET", "/api/estimate/year?year=2027", None).await;
    assert_eq!(y["months"].as_array().unwrap().len(), 1);
    assert_eq!(y["months"][0]["month"], "2027-01");
}

#[tokio::test]
async fn missing_credit_points_give_no_tax_figure() {
    let app = App::start().await;
    let a = app.workplace(10_000, None, true).await;
    app.shift(S1, a, NOV_START, NOV_END).await;
    // Points entered for another year do not count for 2026.
    app.points(2027, 225).await;

    let e = app.ok("GET", "/api/estimate?month=2026-11", None).await;
    assert_eq!(e["credit_points_hundredths"], Value::Null);
    assert_eq!(e["missing_inputs"], json!(["credit_points"]));
    assert!(e["combined_estimate"].is_null());
    assert!(e["per_employer_estimate"].is_null());
    // The gathered inputs are still shown.
    assert_eq!(e["inputs"][0]["hours_gross"], 70_000);

    let y = app.ok("GET", "/api/estimate/year?year=2026", None).await;
    assert_eq!(y["missing_inputs"], json!(["credit_points"]));
    assert_eq!(y["months"], json!([]));
    assert!(y["annual_estimate"].is_null());

    // Zero points is an entered value, not a missing one.
    app.points(2026, 0).await;
    let e = app.ok("GET", "/api/estimate?month=2026-11", None).await;
    assert_eq!(e["missing_inputs"], json!([]));
    assert!(e["combined_estimate"].is_object());
}

#[tokio::test]
async fn per_employer_comparison_with_a_main_employer() {
    let app = App::start().await;
    let main = app.workplace(10_000, None, true).await;
    let second = app.workplace(5_000, None, false).await;
    app.points(2026, 225).await;
    app.shift(S1, main, NOV_START, NOV_END).await;
    app.shift(S2, second, "2026-11-11T06:00:00Z", "2026-11-11T13:00:00Z")
        .await;

    let e = app.ok("GET", "/api/estimate?month=2026-11", None).await;
    assert_eq!(
        e["per_employer_setup"],
        json!({ "main_workplace_id": main, "secondary": "max_rate" })
    );
    let p = &e["per_employer_estimate"];
    assert_eq!(p["model"], "per_employer");
    assert_eq!(p["gross"], e["combined_estimate"]["gross"]);
    let lines = p["workplaces"].as_array().unwrap();
    assert_eq!(lines[0]["workplace_id"], main);
    assert_eq!(lines[0]["withholding"]["basis"], "main");
    assert_eq!(lines[1]["workplace_id"], second);
    assert_eq!(lines[1]["withholding"]["basis"], "secondary_max_rate");
    assert!(lines[1]["withholding"]["flat_rate_bp"].as_i64().unwrap() > 0);

    // A month where only the secondary job worked: the main employer is still in the
    // comparison, with zero pay.
    app.shift(
        "5b4c3d2e-1f0a-4b9c-8d7e-6f5a4b3c2d1e",
        second,
        "2026-10-13T06:00:00Z",
        "2026-10-13T13:00:00Z",
    )
    .await;
    let e = app.ok("GET", "/api/estimate?month=2026-10", None).await;
    assert_eq!(e["inputs"].as_array().unwrap().len(), 1);
    let lines = e["per_employer_estimate"]["workplaces"].as_array().unwrap();
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["workplace_id"], main);
    assert_eq!(lines[0]["gross"], 0);
    assert_eq!(lines[1]["withholding"]["basis"], "secondary_max_rate");
}

#[tokio::test]
async fn travel_work_days_and_idle_workplaces() {
    let app = App::start().await;
    let a = app.workplace(10_000, Some(22_500), false).await;
    let off = app.workplace(10_000, None, false).await;
    let idle = app.workplace(10_000, Some(30_000), false).await;
    app.points(2026, 225).await;
    app.shift(S1, a, NOV_START, NOV_END).await;
    app.shift(S2, a, "2026-11-11T06:00:00Z", "2026-11-11T13:00:00Z")
        .await;
    app.shift(
        "6c5d4e3f-2a1b-4c0d-9e8f-7a6b5c4d3e2f",
        off,
        "2026-11-12T06:00:00Z",
        "2026-11-12T13:00:00Z",
    )
    .await;
    // A later travel entry in force on the month's last day replaces the first.
    app.ok(
        "POST",
        &format!("/api/workplaces/{a}/travel"),
        Some(json!({ "effective_from": "2026-11-20", "monthly_amount_agorot": 25_000 })),
    )
    .await;

    let e = app.ok("GET", "/api/estimate?month=2026-11", None).await;
    let inputs = e["inputs"].as_array().unwrap();
    // The idle workplace (no work, no bonus) does not enter the month, travel or not.
    assert_eq!(inputs.len(), 2, "{inputs:?}");
    assert!(inputs.iter().all(|w| w["workplace_id"] != idle));
    assert_eq!(inputs[0]["workplace_id"], a);
    assert_eq!(inputs[0]["work_days"], 2);
    assert_eq!(inputs[0]["travel_amount"], 25_000);
    assert_eq!(inputs[1]["workplace_id"], off);
    assert_eq!(inputs[1]["travel_amount"], 0);
    let line = &e["combined_estimate"]["workplaces"][0];
    assert_eq!(line["travel"]["amount"], 25_000);
    assert_eq!(line["travel"]["work_days"], 2);
    assert_eq!(line["gross"], 140_000 + 25_000);

    // Travel switched off at the workplace: not counted.
    let mut wp = app.ok("GET", "/api/workplaces", None).await[0].clone();
    for key in [
        "id",
        "archived",
        "current_rate_agorot",
        "below_minimum_wage",
    ] {
        wp.as_object_mut().unwrap().remove(key);
    }
    wp["travel_enabled"] = json!(false);
    wp.as_object_mut().unwrap().remove("travel_monthly_agorot");
    app.ok("PUT", &format!("/api/workplaces/{a}"), Some(wp))
        .await;
    let e = app.ok("GET", "/api/estimate?month=2026-11", None).await;
    assert_eq!(e["inputs"][0]["travel_amount"], 0);
}

#[tokio::test]
async fn credit_points_can_be_cleared() {
    let app = App::start().await;
    app.points(2026, 225).await;
    let cleared = app
        .ok(
            "PUT",
            "/api/tax-profile/2026",
            Some(json!({ "credit_points_hundredths": null })),
        )
        .await;
    assert_eq!(cleared["credit_points_hundredths"], Value::Null);
    let got = app.ok("GET", "/api/tax-profile/2026", None).await;
    assert_eq!(got["credit_points_hundredths"], Value::Null);
    // Clearing again is a no-op.
    app.ok(
        "PUT",
        "/api/tax-profile/2026",
        Some(json!({ "credit_points_hundredths": null })),
    )
    .await;
}
