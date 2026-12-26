//! remote_server::http -- The one HTTP handler: health, PIN, static files and the WebSocket upgrade.
//! Layer: remote-server  Rank: 4 (auth, network, sessions, shared, socket, static_files)
//! Invariant: every request passes the LAN address guard first; a socket needs a valid PIN session.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::{Body, to_bytes};
use axum::extract::{ConnectInfo, FromRequestParts, Request, State, WebSocketUpgrade};
use axum::http::{HeaderValue, Method, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};

use crate::auth::{is_allowed_lan_address, normalize_client_ip};
use crate::network::parse_client_device_label;
use crate::sessions::PinRejection;
use crate::shared::{Shared, now_ms};
use crate::socket::run_socket;
use crate::static_files::serve_static_asset;

const MAX_AUTH_BODY_BYTES: usize = 4096;

/// JSON response with `no-store`.
fn send_json(status: StatusCode, payload: &Value) -> Response {
  (
    status,
    [
      (header::CONTENT_TYPE, "application/json; charset=utf-8"),
      (header::CACHE_CONTROL, "no-store"),
    ],
    payload.to_string(),
  )
    .into_response()
}

fn error_json(status: StatusCode, code: &str, message: &str) -> Response {
  send_json(status, &json!({"code": code, "message": message}))
}

/// `POST /api/auth/pin`.
async fn handle_pin(shared: &Shared, ip: &str, user_agent: &str, body: Body) -> Response {
  let Ok(bytes) = to_bytes(body, MAX_AUTH_BODY_BYTES).await else {
    return error_json(
      StatusCode::PAYLOAD_TOO_LARGE,
      "PAYLOAD_TOO_LARGE",
      "Request body too large.",
    );
  };
  let parsed: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
  if parsed.is_null() {
    return error_json(
      StatusCode::BAD_REQUEST,
      "INVALID_JSON",
      "Expected JSON body with pin.",
    );
  }
  let attempt = parsed.get("pin").and_then(Value::as_str).unwrap_or("");
  let label = parse_client_device_label(user_agent, ip);
  let result = shared.auth().verify_pin(ip, attempt, &label, now_ms());
  match result {
    Ok(session) => send_json(StatusCode::OK, &json!(session)),
    Err(failure) => {
      let status = match failure.code {
        PinRejection::LockedOut => StatusCode::TOO_MANY_REQUESTS,
        PinRejection::InvalidPin => StatusCode::UNAUTHORIZED,
      };
      send_json(status, &json!(failure))
    }
  }
}

/// Value of query parameter `token`; tokens are hex, so nothing needs decoding.
fn token_from_query(query: Option<&str>) -> &str {
  query
    .unwrap_or_default()
    .split('&')
    .find_map(|pair| pair.strip_prefix("token="))
    .unwrap_or_default()
}

/// Read a file of the phone bundle on a blocking thread.
async fn handle_static(shared: &Shared, path: String) -> Response {
  let root = shared.static_dir.clone();
  let served = tokio::task::spawn_blocking(move || serve_static_asset(&root, &path)).await;
  let Ok(asset) = served else {
    return error_json(
      StatusCode::INTERNAL_SERVER_ERROR,
      "INTERNAL",
      "Internal server error",
    );
  };
  let mut response = Response::new(Body::from(asset.body));
  *response.status_mut() = StatusCode::from_u16(asset.status).unwrap_or(StatusCode::OK);
  let headers = response.headers_mut();
  headers.insert(
    header::CONTENT_TYPE,
    HeaderValue::from_static(asset.content_type),
  );
  if let Some(cache) = asset.cache_control {
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
  }
  response
}

/// Handler for every path and method.
pub async fn handle_request(
  State(shared): State<Arc<Shared>>,
  ConnectInfo(peer): ConnectInfo<SocketAddr>,
  request: Request,
) -> Response {
  let ip = normalize_client_ip(&peer.ip().to_string());
  let (mut parts, body) = request.into_parts();
  let is_upgrade = parts.headers.contains_key(header::UPGRADE);
  if !is_allowed_lan_address(&ip) {
    if is_upgrade {
      return StatusCode::FORBIDDEN.into_response();
    }
    return error_json(
      StatusCode::FORBIDDEN,
      "FORBIDDEN_SUBNET",
      "LAN access only.",
    );
  }
  let path = parts.uri.path().to_string();

  if is_upgrade {
    if path != "/ws" {
      return StatusCode::NOT_FOUND.into_response();
    }
    let token = token_from_query(parts.uri.query()).to_string();
    let Some(identity) = shared.auth().validate_token(&token, now_ms()) else {
      return StatusCode::UNAUTHORIZED.into_response();
    };
    return match WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
      Ok(upgrade) => upgrade.on_upgrade(move |socket| run_socket(shared, socket, identity)),
      Err(rejection) => rejection.into_response(),
    };
  }

  if parts.method == Method::GET && path == "/api/health" {
    let pin_length = shared.auth().pin_length();
    return send_json(
      StatusCode::OK,
      &json!({"ok": true, "pinLength": pin_length}),
    );
  }
  if parts.method == Method::POST && path == "/api/auth/pin" {
    let user_agent = parts
      .headers
      .get(header::USER_AGENT)
      .and_then(|value| value.to_str().ok())
      .unwrap_or_default();
    return handle_pin(&shared, &ip, user_agent, body).await;
  }
  if parts.method != Method::GET {
    return error_json(
      StatusCode::METHOD_NOT_ALLOWED,
      "METHOD_NOT_ALLOWED",
      "Method not allowed.",
    );
  }
  handle_static(&shared, path).await
}
