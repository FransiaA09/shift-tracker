//! `api/openapi.json` must describe exactly the routes in `src/routes.rs`.
//!
//! Two checks, so neither side can drift:
//! 1. The `.route(...)` calls in `src/routes.rs` (path + methods) equal the documented
//!    path + method pairs, in both directions.
//! 2. Against the live router: every documented operation is matched (not axum's empty
//!    404/405), and every undocumented method on a documented path answers 405.

mod common;

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use common::TempDb;
use shift_api::auth::account;
use shift_api::{AppState, server};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

const OPENAPI: &str = include_str!("../../../api/openapi.json");
const ROUTES_RS: &str = include_str!("../src/routes.rs");
const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

type Ops = BTreeSet<(String, String)>;

fn documented() -> Ops {
    let doc: serde_json::Value = serde_json::from_str(OPENAPI).expect("openapi.json is JSON");
    assert_eq!(doc["openapi"].as_str().unwrap_or(""), "3.1.0");
    let paths = doc["paths"].as_object().expect("paths object");
    let mut ops = Ops::new();
    for (path, item) in paths {
        for key in item.as_object().expect("path item object").keys() {
            assert!(
                METHODS.contains(&key.as_str()),
                "{path}: unexpected key {key:?} (only operations are used)"
            );
            ops.insert((path.clone(), key.clone()));
        }
    }
    ops
}

/// The byte index of the `)` that closes the `(` at `open`.
fn closing_paren(src: &[u8], open: usize) -> usize {
    let mut depth = 0usize;
    let mut in_str = false;
    for (i, &b) in src.iter().enumerate().skip(open) {
        match b {
            b'"' => in_str = !in_str,
            b'(' if !in_str => depth += 1,
            b')' if !in_str => {
                depth -= 1;
                if depth == 0 {
                    return i;
                }
            }
            _ => {}
        }
    }
    panic!("unbalanced parentheses in routes.rs");
}

/// `(path, method)` for every `.route("path", get(..).post(..))` in routes.rs.
fn routed() -> Ops {
    let src = ROUTES_RS.as_bytes();
    let mut ops = Ops::new();
    let mut from = 0;
    while let Some(pos) = ROUTES_RS[from..].find(".route(") {
        let open = from + pos + ".route".len();
        let close = closing_paren(src, open);
        let call = &ROUTES_RS[open + 1..close];
        let q1 = call.find('"').expect("route path literal");
        let q2 = q1 + 1 + call[q1 + 1..].find('"').expect("closing quote");
        let path = &call[q1 + 1..q2];
        let handlers = &call[q2 + 1..];
        let mut found = 0;
        for method in METHODS {
            let needle = format!("{method}(");
            let mut at = 0;
            while let Some(p) = handlers[at..].find(&needle) {
                let idx = at + p;
                let before = handlers[..idx].chars().next_back().unwrap_or(' ');
                if !(before.is_alphanumeric() || before == '_' || before == ':') {
                    ops.insert((path.to_owned(), method.to_owned()));
                    found += 1;
                }
                at = idx + needle.len();
            }
        }
        assert!(found > 0, "no method found for route {path}");
        from = close;
    }
    assert!(!ops.is_empty(), "no routes parsed from routes.rs");
    ops
}

#[test]
fn every_route_is_documented_and_every_documented_operation_is_routed() {
    let doc = documented();
    let code = routed();
    let missing_in_doc: Vec<_> = code.difference(&doc).collect();
    let missing_in_code: Vec<_> = doc.difference(&code).collect();
    assert!(
        missing_in_doc.is_empty() && missing_in_code.is_empty(),
        "routes.rs and api/openapi.json differ.\n  routed but undocumented: {missing_in_doc:?}\n  \
         documented but not routed: {missing_in_code:?}"
    );
}

#[test]
fn every_referenced_schema_and_response_exists() {
    let doc: serde_json::Value = serde_json::from_str(OPENAPI).unwrap();
    let mut refs = Vec::new();
    collect_refs(&doc, &mut refs);
    assert_ne!(refs.len(), 0, "no $ref found");
    for r in refs {
        let pointer = r.strip_prefix('#').expect("local $ref only");
        assert!(doc.pointer(pointer).is_some(), "dangling $ref {r}");
    }
}

fn collect_refs(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::Object(map) => {
            for (k, child) in map {
                if k == "$ref" {
                    out.push(child.as_str().expect("$ref string").to_owned());
                } else {
                    collect_refs(child, out);
                }
            }
        }
        serde_json::Value::Array(items) => items.iter().for_each(|c| collect_refs(c, out)),
        _ => {}
    }
}

/// Sends one request; returns (status code, lowercased headers, body).
async fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    cookie: Option<&str>,
    json: Option<&str>,
) -> (u16, String, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    if let Some(c) = cookie {
        write!(req, "Cookie: __Host-session={c}\r\n").unwrap();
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
    let (head, body) = raw.split_once("\r\n\r\n").expect("header/body separator");
    let code = head
        .split_whitespace()
        .nth(1)
        .and_then(|c| c.parse().ok())
        .expect("status code");
    (code, head.to_ascii_lowercase(), body.to_owned())
}

/// A concrete URL for a templated path.
fn concrete(path: &str) -> String {
    path.replace("{id}", "1")
        .replace("{effective_from}", "2026-01-01")
        .replace("{year}", "2026")
}

#[tokio::test]
async fn the_live_router_matches_the_document() {
    let db = TempDb::new();
    let pool = db.migrated().await;
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    account::create_user(&pool, now, "owner", "first password".to_owned())
        .await
        .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, rx) = oneshot::channel::<()>();
    let task = tokio::spawn(server::serve(
        listener,
        AppState::new(pool).unwrap(),
        async move {
            let _ = rx.await;
        },
    ));

    // A session, so the session layer lets undocumented methods reach axum's 405.
    let (code, headers, _) = request(
        addr,
        "POST",
        "/api/auth/login",
        None,
        Some(r#"{"username":"owner","password":"first password"}"#),
    )
    .await;
    assert_eq!(code, 204);
    let cookie = headers
        .lines()
        .find_map(|l| l.strip_prefix("set-cookie: __host-session="))
        .and_then(|v| v.split(';').next())
        .expect("session cookie")
        .to_owned();

    let doc = documented();
    let paths: BTreeSet<&String> = doc.iter().map(|(p, _)| p).collect();
    for path in paths {
        let url = concrete(path);
        for method in METHODS {
            let upper = method.to_ascii_uppercase();
            if doc.contains(&(path.clone(), method.to_owned())) {
                // Without a cookie (so logout cannot end the probe session): a matched route
                // answers from the session layer (401) or its handler, always with a JSON body;
                // axum's own refusals (404/405) have an empty body.
                let (code, _, body) = request(addr, &upper, &url, None, None).await;
                let router_refusal = (code == 404 || code == 405) && body.is_empty();
                assert!(
                    !router_refusal,
                    "{method} {path} is documented but the router answered {code}"
                );
            } else {
                let (code, _, _) = request(addr, &upper, &url, Some(&cookie), None).await;
                assert_eq!(code, 405, "{method} {path} is routed but undocumented");
            }
        }
    }

    stop.send(()).unwrap();
    task.await.unwrap().unwrap();
}
