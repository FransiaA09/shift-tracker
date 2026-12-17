//! T1.3 authentication over a real socket with a temporary SQLite file.

mod common;

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::Duration;

use common::TempDb;
use shift_api::auth::account;
use shift_api::clock::Clock;
use shift_api::{AppState, server};
use sqlx::SqlitePool;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const USER: &str = "owner";
const PASSWORD: &str = "first password";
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
    body: String,
}

impl Resp {
    /// The session token from `Set-Cookie`, if one was set to a non-empty value.
    fn cookie(&self) -> Option<String> {
        self.headers
            .lines()
            .filter_map(|l| l.strip_prefix("set-cookie: "))
            .filter_map(|v| v.strip_prefix("__host-session="))
            .map(|v| v.split(';').next().unwrap_or("").to_owned())
            .find(|v| !v.is_empty())
    }

    fn json(&self) -> serde_json::Value {
        serde_json::from_str(&self.body).expect("json body")
    }
}

struct App {
    addr: SocketAddr,
    clock: Arc<TestClock>,
    pool: SqlitePool,
    phrase: String,
    _db: TempDb,
}

impl App {
    async fn start() -> Self {
        let db = TempDb::new();
        let pool = db.migrated().await;
        let phrase = account::create_user(&pool, T0, USER, PASSWORD.to_owned())
            .await
            .unwrap()
            .display();
        let clock = Arc::new(TestClock(AtomicI64::new(T0)));
        let state = AppState::with_clock(pool.clone(), clock.clone()).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(server::serve(listener, state, std::future::pending()));
        Self {
            addr,
            clock,
            pool,
            phrase,
            _db: db,
        }
    }

    fn advance(&self, secs: i64) {
        self.clock.0.fetch_add(secs, Ordering::SeqCst);
    }

    async fn call(
        &self,
        method: &str,
        path: &str,
        cookie: Option<&str>,
        body: Option<serde_json::Value>,
    ) -> Resp {
        let mut stream = TcpStream::connect(self.addr).await.unwrap();
        let body = body.map_or_else(String::new, |b| b.to_string());
        let mut req =
            format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
        if let Some(c) = cookie {
            write!(req, "Cookie: __Host-session={c}\r\n").unwrap();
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
        Resp {
            status: status.split(' ').nth(1).unwrap().parse().unwrap(),
            headers: headers.to_ascii_lowercase(),
            body: body.to_owned(),
        }
    }

    async fn login(&self, password: &str) -> Resp {
        self.call(
            "POST",
            "/api/auth/login",
            None,
            Some(serde_json::json!({ "username": USER, "password": password })),
        )
        .await
    }

    async fn session(&self) -> String {
        let r = self.login(PASSWORD).await;
        assert_eq!(r.status, 204, "{}", r.body);
        r.cookie().expect("session cookie")
    }

    async fn me(&self, cookie: &str) -> u16 {
        self.call("GET", "/api/auth/me", Some(cookie), None)
            .await
            .status
    }
}

#[tokio::test]
async fn protected_routes_need_a_valid_session() {
    let app = App::start().await;
    for (method, path) in [
        ("GET", "/api/auth/me"),
        ("POST", "/api/auth/logout"),
        ("POST", "/api/auth/logout-all"),
        ("POST", "/api/auth/change-password"),
    ] {
        let r = app.call(method, path, None, None).await;
        assert_eq!(r.status, 401, "{method} {path}");
        assert_eq!(r.json()["error"], "unauthenticated");
        assert!(r.json()["message"].is_string());
    }
    let r = app
        .call("GET", "/api/auth/me", Some(&"ab".repeat(32)), None)
        .await;
    assert_eq!(r.status, 401);
    assert!(r.headers.contains("set-cookie: __host-session=; "));
}

#[tokio::test]
async fn login_me_logout() {
    let app = App::start().await;
    let r = app.login("wrong password").await;
    assert_eq!(r.status, 401);
    assert_eq!(r.json()["error"], "invalid_credentials");
    assert!(r.cookie().is_none());

    let r = app.login(PASSWORD).await;
    assert_eq!(r.status, 204);
    for attr in ["httponly", "secure", "samesite=strict", "path=/"] {
        assert!(r.headers.contains(attr), "{attr}: {}", r.headers);
    }
    let cookie = r.cookie().unwrap();

    let r = app.call("GET", "/api/auth/me", Some(&cookie), None).await;
    assert_eq!(r.status, 200);
    assert_eq!(r.json(), serde_json::json!({ "username": USER }));

    // Only hashes are stored: no table holds the token or the password in readable form.
    let dump: Vec<String> = sqlx::query_scalar(
        "SELECT hex(token_hash) FROM session UNION ALL SELECT password_hash FROM user \
         UNION ALL SELECT coalesce(after_json, '') FROM audit_log",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    for v in &dump {
        assert!(!v.to_ascii_lowercase().contains(&cookie));
        assert!(!v.contains(PASSWORD));
    }

    let r = app
        .call("POST", "/api/auth/logout", Some(&cookie), None)
        .await;
    assert_eq!(r.status, 204);
    assert_eq!(app.me(&cookie).await, 401);
}

#[tokio::test]
async fn unknown_fields_are_rejected() {
    let app = App::start().await;
    let r = app
        .call(
            "POST",
            "/api/auth/login",
            None,
            Some(serde_json::json!({ "username": USER, "password": PASSWORD, "admin": true })),
        )
        .await;
    assert_eq!(r.status, 422);
    assert_eq!(r.json()["error"], "invalid_body");
}

#[tokio::test]
async fn logout_all_ends_every_session() {
    let app = App::start().await;
    let a = app.session().await;
    let b = app.session().await;
    let r = app
        .call("POST", "/api/auth/logout-all", Some(&a), None)
        .await;
    assert_eq!(r.status, 204);
    assert_eq!(app.me(&a).await, 401);
    assert_eq!(app.me(&b).await, 401);
}

#[tokio::test]
async fn sessions_expire_when_idle() {
    let app = App::start().await;
    let a = app.session().await;
    app.advance(13 * 24 * 3600);
    assert_eq!(app.me(&a).await, 200);
    app.advance(15 * 24 * 3600);
    assert_eq!(app.me(&a).await, 401);
}

#[tokio::test]
async fn change_password_signs_out_other_sessions() {
    let app = App::start().await;
    let mine = app.session().await;
    let other = app.session().await;

    let r = app
        .call(
            "POST",
            "/api/auth/change-password",
            Some(&mine),
            Some(serde_json::json!({ "current_password": "nope nope", "new_password": "second password" })),
        )
        .await;
    assert_eq!(r.status, 403);

    let r = app
        .call(
            "POST",
            "/api/auth/change-password",
            Some(&mine),
            Some(serde_json::json!({ "current_password": PASSWORD, "new_password": "short" })),
        )
        .await;
    assert_eq!(r.status, 422);
    assert_eq!(r.json()["error"], "password_too_short");

    let r = app
        .call(
            "POST",
            "/api/auth/change-password",
            Some(&mine),
            Some(serde_json::json!({ "current_password": PASSWORD, "new_password": "second password" })),
        )
        .await;
    assert_eq!(r.status, 204);
    assert_eq!(app.me(&mine).await, 200);
    assert_eq!(app.me(&other).await, 401);
    assert_eq!(app.login(PASSWORD).await.status, 401);
    assert_eq!(app.login("second password").await.status, 204);
}

#[tokio::test]
async fn recovery_phrase_works_once_and_signs_out_everyone() {
    let app = App::start().await;
    let old = app.session().await;
    let recover = |phrase: &str, new_password: &str| serde_json::json!({ "username": USER, "recovery_phrase": phrase, "new_password": new_password });

    let wrong = "0000-0000-0000-0000-0000-0000-00";
    let r = app
        .call(
            "POST",
            "/api/auth/recover",
            None,
            Some(recover(wrong, "new password 1")),
        )
        .await;
    assert_eq!(r.status, 401);

    // Typed in lower case without dashes: still accepted.
    let typed = app.phrase.replace('-', " ").to_ascii_lowercase();
    let r = app
        .call(
            "POST",
            "/api/auth/recover",
            None,
            Some(recover(&typed, "new password 1")),
        )
        .await;
    assert_eq!(r.status, 200, "{}", r.body);
    let new_phrase = r.json()["new_recovery_phrase"].as_str().unwrap().to_owned();
    assert_ne!(new_phrase, app.phrase);
    let fresh = r.cookie().expect("signed in after recovery");
    assert_eq!(app.me(&fresh).await, 200);
    assert_eq!(app.me(&old).await, 401);

    // The old phrase is spent.
    let r = app
        .call(
            "POST",
            "/api/auth/recover",
            None,
            Some(recover(&app.phrase, "new password 2")),
        )
        .await;
    assert_eq!(r.status, 401);

    assert_eq!(app.login("new password 1").await.status, 204);
    let r = app
        .call(
            "POST",
            "/api/auth/recover",
            None,
            Some(recover(&new_phrase, "new password 3")),
        )
        .await;
    assert_eq!(r.status, 200);
}

#[tokio::test]
async fn failed_attempts_are_limited_then_released() {
    let app = App::start().await;
    for _ in 0..6 {
        assert_eq!(app.login("wrong password").await.status, 401);
    }
    let r = app.login(PASSWORD).await;
    assert_eq!(r.status, 429);
    assert_eq!(r.json()["error"], "too_many_attempts");
    assert!(r.headers.contains("retry-after: "));
    app.advance(31);
    assert_eq!(app.login(PASSWORD).await.status, 204);
}

#[tokio::test]
async fn unknown_username_cannot_lock_the_owner_out() {
    let app = App::start().await;
    for _ in 0..20 {
        let r = app
            .call(
                "POST",
                "/api/auth/login",
                None,
                Some(serde_json::json!({ "username": "stranger", "password": "guess" })),
            )
            .await;
        assert_eq!(r.status, 401);
    }
    assert_eq!(app.login(PASSWORD).await.status, 204);
}

#[tokio::test]
async fn wrong_current_password_counts_toward_the_limit() {
    let app = App::start().await;
    let cookie = app.session().await;
    for _ in 0..6 {
        let r = app
            .call(
                "POST",
                "/api/auth/change-password",
                Some(&cookie),
                Some(serde_json::json!({ "current_password": "nope", "new_password": "another long password 123" })),
            )
            .await;
        assert_ne!(r.status, 204);
    }
    assert_eq!(app.login(PASSWORD).await.status, 429);
}

#[tokio::test]
async fn console_create_and_reset() {
    let app = App::start().await;
    let s = app.session().await;
    let again = account::create_user(&app.pool, T0, "second", "whatever pw".to_owned()).await;
    assert!(matches!(again, Err(account::AccountError::UserExists)));

    let phrase = account::console_reset(&app.pool, T0, "console password".to_owned())
        .await
        .unwrap()
        .display();
    assert_ne!(phrase, app.phrase);
    assert_eq!(app.me(&s).await, 401);
    assert_eq!(app.login(PASSWORD).await.status, 401);
    assert_eq!(app.login("console password").await.status, 204);
}
