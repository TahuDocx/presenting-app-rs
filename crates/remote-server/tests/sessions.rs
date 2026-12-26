//! PIN check, lockout, expiry and revoke.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_remote_server::sessions::*;

fn manager(pin: &str) -> RemoteAuthManager {
  RemoteAuthManager::new(&RemoteAuthOptions {
    initial_pin: Some(pin.to_string()),
    ..RemoteAuthOptions::default()
  })
}

#[test]
fn authmgr_verifies_pin_and_issues_token() {
  let mut auth = manager("048291");
  assert_eq!(auth.pin(), "048291");
  let bad = auth
    .verify_pin("192.168.1.50", "048290", "", 1000)
    .unwrap_err();
  assert_eq!(
    serde_json::to_value(&bad).unwrap(),
    serde_json::json!({"ok": false, "code": "INVALID_PIN", "remainingAttempts": 4})
  );
  let good = auth
    .verify_pin("192.168.1.50", " 048291 ", "iPhone", 1000)
    .unwrap();
  assert!(good.token.len() >= 32);
  let identity = auth.validate_token(&good.token, 1000).unwrap();
  assert_eq!(identity.client_id, good.client_id);
  assert_eq!(identity.ip, "192.168.1.50");
  assert_eq!(identity.label, "iPhone");
  let unnamed = auth.verify_pin("10.0.0.2", "048291", "  ", 1000).unwrap();
  assert_eq!(
    auth.validate_token(&unnamed.token, 1000).unwrap().label,
    "10.0.0.2"
  );
  assert!(auth.validate_token("nope", 1000).is_none());
}

#[test]
fn authmgr_locks_out_then_recovers() {
  let mut auth = manager("123456");
  let now = 1_000_000;
  for left in [4, 3, 2, 1] {
    let miss = auth
      .verify_pin("192.168.1.77", "000000", "", now)
      .unwrap_err();
    assert_eq!(miss.code, PinRejection::InvalidPin);
    assert_eq!(miss.remaining_attempts, Some(left));
  }
  let fifth = auth
    .verify_pin("192.168.1.77", "000000", "", now)
    .unwrap_err();
  assert_eq!(
    serde_json::to_value(&fifth).unwrap(),
    serde_json::json!({"ok": false, "code": "LOCKED_OUT", "retryAfterSeconds": 60})
  );
  let blocked = auth
    .verify_pin("192.168.1.77", "123456", "", now + 500)
    .unwrap_err();
  assert_eq!(blocked.code, PinRejection::LockedOut);
  assert_eq!(blocked.retry_after_seconds, Some(60));
  assert!(auth.verify_pin("192.168.1.88", "123456", "", now).is_ok());
  assert!(
    auth
      .verify_pin("192.168.1.77", "123456", "", now + 60_001)
      .is_ok()
  );
  assert_eq!(auth.lockout_config(), (5, 60));
}

#[test]
fn authmgr_expires_and_revokes() {
  let mut auth = RemoteAuthManager::new(&RemoteAuthOptions {
    initial_pin: Some("654321".to_string()),
    session_ttl_ms: Some(10_000),
    ..RemoteAuthOptions::default()
  });
  let now = 5_000_000;
  let first = auth.verify_pin("10.0.0.12", "654321", "", now).unwrap();
  let second = auth.verify_pin("10.0.0.13", "654321", "", now).unwrap();
  assert!(auth.validate_token(&first.token, now).is_some());
  assert_eq!(auth.revoke_all_sessions(), 2);
  assert!(auth.validate_token(&first.token, now).is_none());
  assert!(auth.validate_token(&second.token, now).is_none());
  let third = auth.verify_pin("10.0.0.14", "654321", "", now).unwrap();
  assert_eq!(third.expires_at_ms, now + 10_000);
  assert!(auth.validate_token(&third.token, now + 10_001).is_none());
}

#[test]
fn authmgr_pin_length_change() {
  let mut auth = manager("123456");
  auth.set_pin_length(6);
  assert_eq!(auth.pin(), "123456");
  auth.set_pin_length(20);
  assert_eq!(auth.pin_length(), 8);
  assert_eq!(auth.pin().len(), 8);
  assert_eq!(manager("12ab56").pin().len(), 6);
  assert_ne!(manager("12ab56").pin(), "12ab56");
}
