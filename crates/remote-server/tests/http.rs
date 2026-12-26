//! The HTTP handler, called directly: LAN guard, health, PIN endpoint, static files, upgrade gate.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, Request, State};
use axum::http::header;
use presenting_remote_server::http::handle_request;
use presenting_remote_server::shared::Shared;
use serde_json::{Value, json};
use support::config;

const LAN: &str = "192.168.1.50:5000";

struct Reply {
  status: u16,
  content_type: String,
  cache: String,
  body: String,
}

impl Reply {
  fn json(&self) -> Value {
    serde_json::from_str(&self.body).unwrap()
  }
}

/// One request from `peer`, answered on a fresh runtime.
fn send(shared: &Arc<Shared>, peer: &str, request: Request) -> Reply {
  let runtime = tokio::runtime::Runtime::new().unwrap();
  runtime.block_on(async {
    let peer: SocketAddr = peer.parse().unwrap();
    let response = handle_request(State(Arc::clone(shared)), ConnectInfo(peer), request).await;
    let head = |name: header::HeaderName| {
      response
        .headers()
        .get(name)
        .map(|value| value.to_str().unwrap().to_string())
        .unwrap_or_default()
    };
    let (content_type, cache) = (head(header::CONTENT_TYPE), head(header::CACHE_CONTROL));
    let status = response.status().as_u16();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    Reply {
      status,
      content_type,
      cache,
      body: String::from_utf8(bytes.to_vec()).unwrap(),
    }
  })
}

fn request(method: &str, path: &str, body: &str) -> Request {
  Request::builder()
    .method(method)
    .uri(path)
    .header("user-agent", "Mozilla/5.0 (iPhone; CPU iPhone OS 17_0)")
    .body(Body::from(body.to_string()))
    .unwrap()
}

fn upgrade(path: &str) -> Request {
  Request::builder()
    .uri(path)
    .header("connection", "Upgrade")
    .header("upgrade", "websocket")
    .body(Body::empty())
    .unwrap()
}

fn shared(static_dir: &Path) -> Arc<Shared> {
  let (config, host) = config(static_dir);
  Arc::new(Shared::new(config, host))
}

#[test]
fn remhttp_routes() {
  let dir = tempfile::tempdir().unwrap();
  std::fs::write(dir.path().join("index.html"), "Presenting Remote SPA").unwrap();
  let shared = shared(dir.path());

  let health = send(&shared, LAN, request("GET", "/api/health", ""));
  assert_eq!(health.status, 200);
  assert_eq!(health.content_type, "application/json; charset=utf-8");
  assert_eq!(health.cache, "no-store");
  assert_eq!(health.json(), json!({"ok": true, "pinLength": 6}));

  let page = send(&shared, LAN, request("GET", "/service?x=1", ""));
  assert_eq!(
    (page.status, page.body.as_str()),
    (200, "Presenting Remote SPA")
  );
  assert_eq!(page.content_type, "text/html; charset=utf-8");
  assert_eq!(page.cache, "no-cache");
  let missing = send(&shared, LAN, request("GET", "/missing.js", ""));
  assert_eq!((missing.status, missing.cache.as_str()), (404, ""));

  let wrong = send(&shared, LAN, request("DELETE", "/", ""));
  assert_eq!(wrong.status, 405);
  assert_eq!(
    wrong.json(),
    json!({"code": "METHOD_NOT_ALLOWED", "message": "Method not allowed."})
  );
  let outside = send(&shared, "8.8.8.8:5000", request("GET", "/", ""));
  assert_eq!(outside.status, 403);
  assert_eq!(
    outside.json(),
    json!({"code": "FORBIDDEN_SUBNET", "message": "LAN access only."})
  );
}

#[test]
fn remhttp_pin() {
  let shared = shared(Path::new("unused"));
  let pin = shared.auth().pin().to_string();
  let post = |body: &str| send(&shared, LAN, request("POST", "/api/auth/pin", body));

  let good = post(&json!({"pin": pin}).to_string());
  assert_eq!(good.status, 200);
  let session = good.json();
  assert!(session["clientId"].is_string() && session["expiresAtMs"].is_i64());
  let token = session["token"].as_str().unwrap();
  let identity = shared.auth().validate_token(token, 0).unwrap();
  assert_eq!(
    (identity.ip.as_str(), identity.label.as_str()),
    ("192.168.1.50", "iPhone")
  );

  for (body, status, code, left) in [
    ("not json", 400, "INVALID_JSON", None),
    ("null", 400, "INVALID_JSON", None),
    ("{\"pin\":123456}", 401, "INVALID_PIN", Some(4)),
    ("{}", 401, "INVALID_PIN", Some(3)),
    ("[]", 401, "INVALID_PIN", Some(2)),
    ("{\"pin\":\"x\"}", 401, "INVALID_PIN", Some(1)),
    ("{\"pin\":\"x\"}", 429, "LOCKED_OUT", None),
  ] {
    let reply = post(body);
    assert_eq!(reply.status, status, "{body}");
    assert_eq!(reply.json()["code"], code);
    assert_eq!(reply.json()["remainingAttempts"].as_i64(), left);
  }
  assert_eq!(post(&"x".repeat(4096)).json()["code"], "INVALID_JSON");
  let big = post(&"x".repeat(4097));
  assert_eq!(big.status, 413);
  assert_eq!(
    big.json(),
    json!({"code": "PAYLOAD_TOO_LARGE", "message": "Request body too large."})
  );
}

#[test]
fn remhttp_upgrade_gate() {
  let shared = shared(Path::new("unused"));
  for (peer, path, status) in [
    ("8.8.8.8:5000", "/ws", 403),
    (LAN, "/other", 404),
    (LAN, "/ws", 401),
    (LAN, "/ws?token=nope", 401),
  ] {
    assert_eq!(send(&shared, peer, upgrade(path)).status, status, "{path}");
  }
}
