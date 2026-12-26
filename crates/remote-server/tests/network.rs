//! LAN address order, device labels and the QR code.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use presenting_remote_server::network::*;

fn raw(name: &str, address: &str, is_ipv4: bool, is_internal: bool) -> RawInterface {
  RawInterface {
    name: name.to_string(),
    address: address.to_string(),
    is_ipv4,
    is_internal,
  }
}

#[test]
fn lannet_ranks_private_first() {
  let list = rank_lan_interfaces(
    7777,
    &[
      raw("Loopback", "127.0.0.1", true, true),
      raw("LinkLocal", "169.254.8.4", true, false),
      raw("Wi-Fi", "fe80::1", false, false),
      raw("Wi-Fi", "192.168.1.42", true, false),
      raw("Copy", "192.168.1.42", true, false),
      raw("VPN", "10.8.0.2", true, false),
      raw("Docker", "172.17.0.1", true, false),
      raw("Public", "172.32.0.1", true, false),
    ],
  );
  let addresses: Vec<&str> = list.iter().map(|i| i.address.as_str()).collect();
  assert_eq!(
    addresses,
    [
      "192.168.1.42",
      "10.8.0.2",
      "172.17.0.1",
      "169.254.8.4",
      "172.32.0.1"
    ]
  );
  assert_eq!(list[0].name, "Wi-Fi");
  assert_eq!(list[0].url, "http://192.168.1.42:7777");
}

#[test]
fn lannet_falls_back_to_loopback() {
  let list = rank_lan_interfaces(80, &[raw("lo", "127.0.0.1", true, true)]);
  assert_eq!(list.len(), 1);
  assert_eq!(list[0].name, "Loopback");
  assert_eq!(list[0].url, "http://127.0.0.1:80");
  assert!(!list_lan_interfaces(80).is_empty());
}

#[test]
fn lannet_device_labels() {
  for (agent, label) in [
    ("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0)", "iPhone"),
    ("Mozilla/5.0 (Linux; Android 14; Pixel 8)", "Android"),
    ("Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X)", "iPad"),
    (
      "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)",
      "Mac Browser",
    ),
    (
      "Mozilla/5.0 (Windows NT 10.0; Win64; x64)",
      "Windows Browser",
    ),
    ("Mozilla/5.0 (X11; Linux x86_64)", "Linux Browser"),
    ("curl/8.0", "192.168.1.9"),
    ("", "192.168.1.9"),
  ] {
    assert_eq!(parse_client_device_label(agent, "192.168.1.9"), label);
  }
}

#[test]
fn lannet_qr_svg() {
  let svg = generate_remote_qr_svg("http://192.168.1.42:7777").unwrap();
  assert!(svg.starts_with("<svg "));
  assert!(svg.contains("viewBox=\"0 0 29 29\""));
  assert!(svg.contains("#0d0b08") && svg.contains("#ffffff"));
  // Top-left finder pattern: 7 dark modules in the first row, then a light one.
  assert!(svg.contains("M2 2h1") && svg.contains("M8 2h1") && !svg.contains("M9 2h1"));
  assert!(generate_remote_qr_svg(&"x".repeat(5000)).is_none());
}
