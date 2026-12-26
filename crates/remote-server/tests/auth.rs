//! PIN digits and the LAN allow list.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_remote_server::auth::*;

#[test]
fn authpin_generates_clamped_digits() {
  for (asked, len) in [(2, 4), (6, 6), (12, 8)] {
    let pin = generate_numeric_pin(asked);
    assert_eq!(pin.len(), len);
    assert!(pin.bytes().all(|b| b.is_ascii_digit()));
  }
}

#[test]
fn authpin_lan_allow_list() {
  assert_eq!(normalize_client_ip("::ffff:192.168.1.15"), "192.168.1.15");
  for ip in [
    "127.0.0.1",
    "::1",
    "::ffff:10.12.34.56",
    "172.16.0.5",
    "172.31.255.254",
    "192.168.0.101",
    "169.254.10.20",
    "fe80::1",
    "fd12:3456:789a::1",
  ] {
    assert!(is_allowed_lan_address(ip), "{ip}");
  }
  for ip in [
    "8.8.8.8",
    "172.15.255.255",
    "172.32.0.1",
    "203.0.113.10",
    "2001:4860:4860::8888",
    "",
    "10.0.0",
    "10.0.0.256",
    "10.0.0.1.5",
    "+10.0.0.1",
  ] {
    assert!(!is_allowed_lan_address(ip), "{ip}");
  }
}
