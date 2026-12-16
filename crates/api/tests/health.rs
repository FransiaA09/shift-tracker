//! T1.1 skeleton: GET /api/health over a real socket, and graceful shutdown.

mod common;

use std::net::SocketAddr;
use std::time::Duration;

use common::TempDb;
use shift_api::{AppState, server};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::oneshot;

/// Sends one HTTP/1.1 request and returns (status line, headers, body).
async fn request(addr: SocketAddr, method: &str, path: &str) -> (String, String, String) {
    let mut stream = TcpStream::connect(addr).await.unwrap();
    let req = format!("{method} {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).await.unwrap();
    let mut raw = String::new();
    tokio::time::timeout(Duration::from_secs(10), stream.read_to_string(&mut raw))
        .await
        .expect("response within 10 s")
        .unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").expect("header/body separator");
    let (status, headers) = head.split_once("\r\n").unwrap_or((head, ""));
    (
        status.to_owned(),
        headers.to_ascii_lowercase(),
        body.to_owned(),
    )
}

struct Running {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    task: tokio::task::JoinHandle<std::io::Result<()>>,
}

async fn start(state: AppState) -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, rx) = oneshot::channel::<()>();
    let task = tokio::spawn(server::serve(listener, state, async move {
        let _ = rx.await;
    }));
    Running { addr, stop, task }
}

#[tokio::test]
async fn health_returns_ok_json_and_the_server_shuts_down_gracefully() {
    let db = TempDb::new();
    let pool = db.migrated().await;
    let running = start(AppState::new(pool.clone()).unwrap()).await;

    let (status, headers, body) = request(running.addr, "GET", "/api/health").await;
    assert_eq!(status, "HTTP/1.1 200 OK");
    assert!(
        headers.contains("content-type: application/json"),
        "{headers}"
    );
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json, serde_json::json!({ "status": "ok" }));

    running.stop.send(()).unwrap();
    let result = tokio::time::timeout(Duration::from_secs(10), running.task)
        .await
        .expect("server stops within 10 s after the shutdown signal")
        .unwrap();
    assert!(result.is_ok(), "{result:?}");

    // After shutdown the port no longer accepts connections.
    assert!(TcpStream::connect(running.addr).await.is_err());
    pool.close().await;
}

#[tokio::test]
async fn unknown_paths_and_methods_are_refused() {
    let db = TempDb::new();
    let pool = db.migrated().await;
    let running = start(AppState::new(pool).unwrap()).await;

    let (status, _, _) = request(running.addr, "GET", "/api/nope").await;
    assert_eq!(status, "HTTP/1.1 404 Not Found");
    let (status, _, _) = request(running.addr, "POST", "/api/health").await;
    assert_eq!(status, "HTTP/1.1 405 Method Not Allowed");

    running.stop.send(()).unwrap();
    running.task.await.unwrap().unwrap();
}

#[tokio::test]
async fn health_reports_unavailable_when_the_database_is_gone() {
    let db = TempDb::new();
    let pool = db.migrated().await;
    pool.close().await;
    let running = start(AppState::new(pool).unwrap()).await;

    let (status, _, body) = request(running.addr, "GET", "/api/health").await;
    assert_eq!(status, "HTTP/1.1 503 Service Unavailable");
    let json: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(json, serde_json::json!({ "status": "unavailable" }));

    running.stop.send(()).unwrap();
    running.task.await.unwrap().unwrap();
}
