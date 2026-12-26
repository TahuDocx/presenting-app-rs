//! remote_server::network -- LAN IPv4 list, QR code SVG, and device labels from user agents.
//! Layer: remote-server  Rank: 0 (core types, if-addrs, qrcode)
//! Invariant: only IPv4 LAN addresses are offered; the PIN is never part of a URL or QR code.

use presenting_core::remote_model::RemoteInterfaceInfo;
use qrcode::{Color, EcLevel, QrCode};

/// One OS network address as `rank_lan_interfaces` reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawInterface {
  /// Interface name.
  pub name: String,
  /// Address text.
  pub address: String,
  /// True for IPv4.
  pub is_ipv4: bool,
  /// True for loopback.
  pub is_internal: bool,
}

/// Sort key: 192.168 first, then 10, 172.16-31, link-local, others.
fn score_lan_address(address: &str) -> u8 {
  let mut parts = address.split('.').map(|part| part.parse::<u8>().ok());
  match (parts.next().flatten(), parts.next().flatten()) {
    (Some(192), Some(168)) => 0,
    (Some(10), _) => 1,
    (Some(172), Some(16..=31)) => 2,
    (Some(169), Some(254)) => 3,
    _ => 4,
  }
}

fn interface_info(name: &str, address: &str, port: u16) -> RemoteInterfaceInfo {
  RemoteInterfaceInfo {
    name: name.to_string(),
    address: address.to_string(),
    url: format!("http://{address}:{port}"),
  }
}

/// External IPv4 addresses, unique, best LAN address first; a loopback entry when there are none.
#[must_use]
pub fn rank_lan_interfaces(port: u16, raw: &[RawInterface]) -> Vec<RemoteInterfaceInfo> {
  let mut found: Vec<RemoteInterfaceInfo> = Vec::new();
  for entry in raw {
    if !entry.is_ipv4 || entry.is_internal || found.iter().any(|f| f.address == entry.address) {
      continue;
    }
    found.push(interface_info(&entry.name, &entry.address, port));
  }
  found.sort_by(|a, b| {
    score_lan_address(&a.address)
      .cmp(&score_lan_address(&b.address))
      .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
  });
  if found.is_empty() {
    found.push(interface_info("Loopback", "127.0.0.1", port));
  }
  found
}

/// `rank_lan_interfaces` over the addresses of this computer.
#[must_use]
pub fn list_lan_interfaces(port: u16) -> Vec<RemoteInterfaceInfo> {
  let raw: Vec<RawInterface> = if_addrs::get_if_addrs()
    .unwrap_or_default()
    .into_iter()
    .map(|iface| RawInterface {
      address: iface.ip().to_string(),
      is_ipv4: iface.ip().is_ipv4(),
      is_internal: iface.is_loopback(),
      name: iface.name,
    })
    .collect();
  rank_lan_interfaces(port, &raw)
}

/// QR code of `url` as inline SVG: error level M, 2 module margin, `#0d0b08` on `#ffffff`.
/// `None` when the text does not fit a QR code.
#[must_use]
pub fn generate_remote_qr_svg(url: &str) -> Option<String> {
  const MARGIN: usize = 2;
  let code = QrCode::with_error_correction_level(url, EcLevel::M).ok()?;
  let width = code.width();
  let size = width + MARGIN * 2;
  let mut path = String::new();
  for (index, color) in code.to_colors().into_iter().enumerate() {
    if color == Color::Dark {
      let (x, y) = (index % width + MARGIN, index / width + MARGIN);
      path.push_str(&format!("M{x} {y}h1v1h-1z"));
    }
  }
  Some(format!(
    "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {size} {size}\" shape-rendering=\"crispEdges\">\
     <path fill=\"#ffffff\" d=\"M0 0h{size}v{size}H0z\"/><path fill=\"#0d0b08\" d=\"{path}\"/></svg>"
  ))
}

/// Short device name from a user agent, else `fallback_ip`.
#[must_use]
pub fn parse_client_device_label(user_agent: &str, fallback_ip: &str) -> String {
  const LABELS: [(&str, &str); 7] = [
    ("iphone", "iPhone"),
    ("ipad", "iPad"),
    ("android", "Android"),
    ("macintosh", "Mac Browser"),
    ("mac os x", "Mac Browser"),
    ("windows", "Windows Browser"),
    ("linux", "Linux Browser"),
  ];
  let agent = user_agent.to_lowercase();
  LABELS
    .iter()
    .find(|(needle, _)| agent.contains(needle))
    .map_or(fallback_ip, |(_, label)| label)
    .to_string()
}
