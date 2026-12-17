//! Origin-secret check (ADR-0002 item 2) over a real socket with a temporary SQLite file.

mod common;

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::Duration;

use common::TempDb;
use shift_api::auth::account;
use shift_api::origin::OriginSecrets;
use shift_api::{AppState, server};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

const CURRENT: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
const PREVIOUS: &str = "fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210";
const LOGIN: &str = r#"{"username":"owner","password":"first password"}"#;

async fn start(secrets: OriginSecrets) -> (SocketAddr, TempDb) {
    let db = TempDb::new();
    let pool = db.migrated().await;
    account::create_user(&pool, 1_800_000_000, "owner", "first password".to_owned())
        .await
        .unwrap();
    let state = AppState::new(pool).unwrap().with_origin_secrets(secrets);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(server::serve(listener, state, std::future::pending()));
    (addr, db)
}

/// (status, body)
async fn send(
    addr: SocketAddr,
    method: &str,
    path: &str,
    secret: Option<&str>,
    json: Option<&str>,
) -> (u16, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if let Some(s) = secret {
        write!(req, "x-origin-secret: {s}\r\n").unwrap();
    }
    let body = json.unwrap_or("");
    if json.is_some() {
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
    let code = head.split_whitespace().nth(1).unwrap().parse().unwrap();
    (code, body.to_owned())
}

#[tokio::test]
async fn requests_without_the_secret_are_refused_without_detail() {
    let (addr, _db) = start(OriginSecrets::new(&[CURRENT, PREVIOUS])).await;
    let wrong = "x".repeat(64);
    let near = format!("{}0", &CURRENT[..63]);
    for secret in [None, Some(""), Some(wrong.as_str()), Some(near.as_str())] {
        for (method, path, json) in [
            ("GET", "/api/health", None),
            ("POST", "/api/auth/login", Some(LOGIN)),
            ("GET", "/api/workplaces", None),
            ("GET", "/api/no-such-route", None),
        ] {
            let (code, body) = send(addr, method, path, secret, json).await;
            assert_eq!(code, 404, "{method} {path} with {secret:?}");
            assert!(body.is_empty(), "{method} {path}: refusal has no body");
        }
    }
    // A failed refusal never reaches the login limiter or the audit log: the right secret
    // still signs in at once.
    let (code, _) = send(addr, "POST", "/api/auth/login", Some(CURRENT), Some(LOGIN)).await;
    assert_eq!(code, 204);
}

#[tokio::test]
async fn current_and_previous_secrets_are_accepted() {
    let (addr, _db) = start(OriginSecrets::new(&[CURRENT, PREVIOUS])).await;
    for secret in [CURRENT, PREVIOUS] {
        let (code, body) = send(addr, "GET", "/api/health", Some(secret), None).await;
        assert_eq!((code, body.as_str()), (200, r#"{"status":"ok"}"#));
        // Past the origin check, the session layer answers as usual.
        let (code, _) = send(addr, "GET", "/api/workplaces", Some(secret), None).await;
        assert_eq!(code, 401);
    }
}

#[tokio::test]
async fn no_secret_configured_means_no_check() {
    let (addr, _db) = start(OriginSecrets::none()).await;
    let (code, _) = send(addr, "GET", "/api/health", None, None).await;
    assert_eq!(code, 200);
    let (code, _) = send(addr, "GET", "/api/health", Some("anything"), None).await;
    assert_eq!(code, 200);
}
