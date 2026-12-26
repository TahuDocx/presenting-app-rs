//! remote_server::sessions -- PIN check, session tokens and per-IP lockout.
//! Layer: remote-server  Rank: 1 (auth, core::js_text and rand only)
//! Invariant: sessions are PIN-gated, expire and can be revoked; time comes in as `now_ms`.

use std::collections::HashMap;

use presenting_core::js_text::js_trim;
use serde::Serialize;

use crate::auth::{clamp_pin_length, generate_numeric_pin, normalize_client_ip};

/// Wrong PINs allowed before an IP is locked out.
pub const DEFAULT_MAX_FAILED_ATTEMPTS: u32 = 5;
/// Lockout length in milliseconds.
pub const DEFAULT_LOCKOUT_MS: i64 = 60_000;
/// Session lifetime in milliseconds (12 hours).
pub const DEFAULT_SESSION_TTL_MS: i64 = 12 * 60 * 60 * 1000;
/// Options of `RemoteAuthManager::new`; `None` uses the default.
#[derive(Debug, Clone, Default)]
pub struct RemoteAuthOptions {
  /// PIN digit count (default 6).
  pub pin_length: Option<u32>,
  /// Fixed first PIN; ignored unless it is 4 to 8 ASCII digits.
  pub initial_pin: Option<String>,
  /// Wrong PINs before lockout (at least 1).
  pub max_failed_attempts: Option<u32>,
  /// Lockout length in milliseconds (at least 1000).
  pub lockout_ms: Option<i64>,
  /// Session lifetime in milliseconds (at least 1000).
  pub session_ttl_ms: Option<i64>,
}

/// Why a PIN was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PinRejection {
  /// Wrong PIN.
  InvalidPin,
  /// Too many wrong PINs from this IP.
  LockedOut,
}

/// Issued session (`PinAuthResult` with `ok: true`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IssuedSession {
  /// Session token the phone sends on the WebSocket URL.
  pub token: String,
  /// Client id shown in the client list.
  pub client_id: String,
  /// Expiry in epoch milliseconds.
  pub expires_at_ms: i64,
}

/// Refused PIN (`PinAuthResult` with `ok: false`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PinFailure {
  /// Always `false`; part of the JSON contract.
  pub ok: bool,
  /// Reason.
  pub code: PinRejection,
  /// Seconds until the IP may try again (lockout only).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub retry_after_seconds: Option<i64>,
  /// Tries left before lockout (wrong PIN only).
  #[serde(skip_serializing_if = "Option::is_none")]
  pub remaining_attempts: Option<u32>,
}

/// Identity behind a valid token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionIdentity {
  /// Client id.
  pub client_id: String,
  /// Client IP.
  pub ip: String,
  /// Device label.
  pub label: String,
}

struct SessionRecord {
  identity: SessionIdentity,
  expires_at_ms: i64,
}

#[derive(Clone, Copy)]
struct FailureRecord {
  count: u32,
  locked_until_ms: i64,
}

/// In-memory PIN and session manager. Time is passed in as `now_ms`.
pub struct RemoteAuthManager {
  pin_length: u32,
  active_pin: String,
  max_failed: u32,
  lockout_ms: i64,
  session_ttl_ms: i64,
  sessions: HashMap<String, SessionRecord>,
  failures: HashMap<String, FailureRecord>,
}

/// `N` random bytes as lowercase hex.
fn random_hex<const N: usize>() -> String {
  (0..N)
    .map(|_| format!("{:02x}", rand::random::<u8>()))
    .collect()
}

/// Equality that does not stop at the first different byte.
fn constant_time_eq(a: &str, b: &str) -> bool {
  let (a, b) = (a.as_bytes(), b.as_bytes());
  if a.len() != b.len() {
    return false;
  }
  a.iter().zip(b).fold(0u8, |diff, (x, y)| diff | (x ^ y)) == 0
}

impl RemoteAuthManager {
  /// Build a manager with a fixed or random PIN.
  #[must_use]
  pub fn new(options: &RemoteAuthOptions) -> Self {
    let pin_length = clamp_pin_length(options.pin_length.unwrap_or(6));
    let active_pin = options
      .initial_pin
      .clone()
      .filter(|pin| (4..=8).contains(&pin.len()) && pin.bytes().all(|b| b.is_ascii_digit()))
      .unwrap_or_else(|| generate_numeric_pin(pin_length));
    Self {
      pin_length,
      active_pin,
      max_failed: options
        .max_failed_attempts
        .unwrap_or(DEFAULT_MAX_FAILED_ATTEMPTS)
        .max(1),
      lockout_ms: options.lockout_ms.unwrap_or(DEFAULT_LOCKOUT_MS).max(1000),
      session_ttl_ms: options
        .session_ttl_ms
        .unwrap_or(DEFAULT_SESSION_TTL_MS)
        .max(1000),
      sessions: HashMap::new(),
      failures: HashMap::new(),
    }
  }

  /// Current PIN.
  #[must_use]
  pub fn pin(&self) -> &str {
    &self.active_pin
  }

  /// Current PIN digit count.
  #[must_use]
  pub fn pin_length(&self) -> u32 {
    self.pin_length
  }

  /// Change the digit count; a real change also makes a new PIN.
  pub fn set_pin_length(&mut self, length: u32) {
    let clamped = clamp_pin_length(length);
    if clamped != self.pin_length {
      self.pin_length = clamped;
      self.regenerate_pin();
    }
  }

  /// Make a new PIN of the current length. Existing sessions stay valid.
  pub fn regenerate_pin(&mut self) {
    self.active_pin = generate_numeric_pin(self.pin_length);
  }

  /// Check a PIN attempt and issue a session token.
  ///
  /// # Errors
  /// `PinFailure` with `LockedOut` while the IP is locked or on the last allowed miss, else `InvalidPin`.
  pub fn verify_pin(
    &mut self,
    client_ip: &str,
    pin_attempt: &str,
    device_label: &str,
    now_ms: i64,
  ) -> Result<IssuedSession, PinFailure> {
    let mut ip = normalize_client_ip(client_ip);
    if ip.is_empty() {
      ip = "unknown".to_string();
    }
    let locked = |retry_ms: i64| PinFailure {
      ok: false,
      code: PinRejection::LockedOut,
      retry_after_seconds: Some(retry_ms.saturating_add(999) / 1000),
      remaining_attempts: None,
    };

    if let Some(failure) = self.failures.get(&ip).copied()
      && failure.locked_until_ms > 0
    {
      if failure.locked_until_ms > now_ms {
        return Err(locked(failure.locked_until_ms - now_ms));
      }
      self.failures.remove(&ip);
    }

    if !constant_time_eq(js_trim(pin_attempt), &self.active_pin) {
      let count = self.failures.get(&ip).map_or(0, |f| f.count) + 1;
      let is_locked = count >= self.max_failed;
      let locked_until_ms = if is_locked {
        now_ms + self.lockout_ms
      } else {
        0
      };
      self.failures.insert(
        ip,
        FailureRecord {
          count,
          locked_until_ms,
        },
      );
      if is_locked {
        return Err(locked(self.lockout_ms));
      }
      return Err(PinFailure {
        ok: false,
        code: PinRejection::InvalidPin,
        retry_after_seconds: None,
        remaining_attempts: Some(self.max_failed - count),
      });
    }

    self.failures.remove(&ip);
    self
      .sessions
      .retain(|_, record| record.expires_at_ms > now_ms);

    let label = match js_trim(device_label) {
      "" => ip.clone(),
      text => text.to_string(),
    };
    let issued = IssuedSession {
      token: random_hex::<24>(),
      client_id: random_hex::<8>(),
      expires_at_ms: now_ms + self.session_ttl_ms,
    };
    self.sessions.insert(
      issued.token.clone(),
      SessionRecord {
        identity: SessionIdentity {
          client_id: issued.client_id.clone(),
          ip,
          label,
        },
        expires_at_ms: issued.expires_at_ms,
      },
    );
    Ok(issued)
  }

  /// Identity for a live token; an expired token is dropped.
  pub fn validate_token(&mut self, token: &str, now_ms: i64) -> Option<SessionIdentity> {
    let record = self.sessions.get(token)?;
    if record.expires_at_ms <= now_ms {
      self.sessions.remove(token);
      return None;
    }
    Some(record.identity.clone())
  }

  /// Drop every session; returns how many there were.
  pub fn revoke_all_sessions(&mut self) -> usize {
    let count = self.sessions.len();
    self.sessions.clear();
    count
  }

  /// `(max failed attempts, lockout seconds rounded up)`.
  #[must_use]
  pub fn lockout_config(&self) -> (u32, u32) {
    let seconds = u32::try_from(self.lockout_ms.saturating_add(999) / 1000).unwrap_or(u32::MAX);
    (self.max_failed, seconds)
  }
}
