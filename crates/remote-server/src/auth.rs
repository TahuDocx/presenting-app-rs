//! remote_server::auth -- PIN generation and the LAN address guard.
//! Layer: remote-server  Rank: 0 (core::js_text and rand only)
//! Invariant: only LAN or loopback peers pass.

use presenting_core::js_text::js_trim;

/// Shortest PIN.
pub const MIN_PIN_LENGTH: u32 = 4;
/// Longest PIN.
pub const MAX_PIN_LENGTH: u32 = 8;

/// Clamp a PIN digit count to 4..=8.
#[must_use]
pub fn clamp_pin_length(length: u32) -> u32 {
  length.clamp(MIN_PIN_LENGTH, MAX_PIN_LENGTH)
}

/// Random numeric PIN of `clamp_pin_length(length)` digits; leading zeros are kept.
#[must_use]
pub fn generate_numeric_pin(length: u32) -> String {
  (0..clamp_pin_length(length))
    .map(|_| char::from(b'0' + rand::random_range(0..10u8)))
    .collect()
}

/// Trimmed lowercase peer address without the `::ffff:` IPv4-mapped prefix.
#[must_use]
pub fn normalize_client_ip(raw_ip: &str) -> String {
  let trimmed = js_trim(raw_ip).to_lowercase();
  match trimmed.strip_prefix("::ffff:") {
    Some(rest) => rest.to_string(),
    None => trimmed,
  }
}

/// True for a dotted quad in a loopback, RFC 1918 or link-local range.
fn is_private_or_loopback_ipv4(ip: &str) -> bool {
  let mut octets = Vec::with_capacity(4);
  for part in ip.split('.') {
    if part.is_empty() || part.len() > 3 || !part.bytes().all(|b| b.is_ascii_digit()) {
      return false;
    }
    match part.parse::<u8>() {
      Ok(num) => octets.push(num),
      Err(_) => return false,
    }
  }
  matches!(
    octets.as_slice(),
    [127 | 10, _, _, _] | [172, 16..=31, _, _] | [192, 168, _, _] | [169, 254, _, _]
  )
}

/// LAN-only trust boundary: loopback, RFC 1918, link-local, and IPv6 ULA / link-local peers.
#[must_use]
pub fn is_allowed_lan_address(raw_ip: &str) -> bool {
  let ip = normalize_client_ip(raw_ip);
  if ip.is_empty() {
    return false;
  }
  if ip == "::1" {
    return true;
  }
  if ip.contains('.') {
    return is_private_or_loopback_ipv4(&ip);
  }
  let first = ip.split(':').next().unwrap_or_default();
  if first.is_empty() || first.len() > 4 || !first.bytes().all(|b| b.is_ascii_hexdigit()) {
    return false;
  }
  u16::from_str_radix(first, 16)
    .is_ok_and(|value| value & 0xfe00 == 0xfc00 || value & 0xffc0 == 0xfe80)
}
