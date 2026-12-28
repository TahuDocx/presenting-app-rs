//! ui::bind::remote_settings -- Remote tab of the Settings dialog (React `SettingsModal.tsx`, tab "remote").
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the switch, the PIN, the interface and the sessions act at once; the port and the PIN length are
//! part of the settings draft.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::remote_model::RemoteServerStatus;
use slint::{ComponentHandle, Image, Model, ModelRc, SharedString, VecModel};

use super::Studio;
use crate::state::control::{ControlState, SettingsTabId};
use crate::{ControlWindow, RemoteBridge};

thread_local! {
  /// SVG text of the QR code on screen, so that a refresh does not read the same picture again.
  static SHOWN_QR: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  SHOWN_QR.take();
  let bridge = window.global::<RemoteBridge>();
  let st = Rc::clone(studio);
  bridge.on_enabled_switched(move |is_on| {
    st.dispatch(move |state, be| {
      if let Some(draft) = &mut state.settings_draft {
        draft.machine.remote.enabled = is_on;
      }
      state.set_remote_enabled(be, is_on);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_interface_chosen(move |index| {
    st.dispatch(move |state, be| {
      let status = state.remote_status.as_ref();
      let at = usize::try_from(index).ok();
      let chosen = status.and_then(|status| status.interfaces.get(at?));
      if let Some(address) = chosen.map(|chosen| chosen.address.clone()) {
        state.select_remote_interface(be, &address);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_pin_clicked(move || st.dispatch(|state, be| state.regenerate_remote_pin(be)));
  let st = Rc::clone(studio);
  bridge.on_revoke_clicked(move || st.dispatch(|state, be| state.revoke_remote_sessions(be)));
  let st = Rc::clone(studio);
  bridge.on_port_edited(move |port| {
    st.dispatch(move |state, _| {
      if let (Some(draft), Ok(port)) = (&mut state.settings_draft, u16::try_from(port)) {
        draft.machine.remote.port = port;
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_pin_length_edited(move |length| {
    st.dispatch(move |state, _| {
      if let (Some(draft), Ok(length)) = (&mut state.settings_draft, u32::try_from(length)) {
        draft.machine.pin_length = length;
      }
    });
  });
}

/// "2 connected (iPhone, Android)".
fn phones(status: Option<&RemoteServerStatus>) -> String {
  let clients = status.map_or(&[][..], |status| &status.connected_clients);
  let count = clients.len();
  if clients.is_empty() {
    return format!("{count} connected");
  }
  let names: Vec<&str> = clients.iter().map(|client| client.label.as_str()).collect();
  format!("{count} connected ({})", names.join(", "))
}

/// Interface names and the chosen one; no names when there is nothing to choose.
fn interfaces(status: Option<&RemoteServerStatus>) -> (Vec<SharedString>, i32) {
  let Some(status) = status.filter(|status| status.interfaces.len() > 1) else {
    return (Vec::new(), -1);
  };
  let Some(address) = &status.selected_address else {
    return (Vec::new(), -1);
  };
  let all = status.interfaces.iter();
  let at = all.clone().position(|item| item.address == *address);
  let names = all.map(|item| format!("{} ({})", item.name, item.address).into());
  let at = at.and_then(|at| i32::try_from(at).ok());
  (names.collect(), at.unwrap_or(-1))
}

fn show_qr(bridge: &RemoteBridge<'_>, svg: Option<&str>) {
  SHOWN_QR.with_borrow_mut(|shown| {
    if shown.as_deref() == svg {
      return;
    }
    let image = svg.and_then(|svg| Image::load_from_svg_data(svg.as_bytes()).ok());
    bridge.set_has_qr(image.is_some());
    bridge.set_qr(image.unwrap_or_default());
    *shown = svg.map(str::to_string);
  });
}

/// Copy the server's status and the draft to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<RemoteBridge>();
  let is_open = state.settings_modal_open && state.settings_active_tab == SettingsTabId::Remote;
  let Some(draft) = state.settings_draft.as_ref().filter(|_| is_open) else {
    bridge.set_open(false);
    return;
  };
  let machine = &draft.machine;
  let status = state.remote_status.as_ref();
  let url = status.and_then(|status| status.url.as_deref());
  let host = url.map(|url| {
    let host = url.strip_prefix("https://");
    host.or(url.strip_prefix("http://")).unwrap_or(url)
  });
  let local = format!("127.0.0.1:{}", machine.remote.port);
  bridge.set_enabled(machine.remote.enabled);
  bridge.set_error(
    status
      .and_then(|status| status.error.as_deref())
      .unwrap_or("")
      .into(),
  );
  bridge.set_has_url(url.is_some_and(|url| !url.is_empty()));
  bridge.set_url(
    url
      .map_or_else(|| format!("http://{local}"), str::to_string)
      .into(),
  );
  bridge.set_host(host.unwrap_or(&local).into());
  let (names, at) = interfaces(status);
  // The same list again would close an open drop-down.
  if !bridge.get_interfaces().iter().eq(names.iter().cloned()) {
    bridge.set_interfaces(ModelRc::new(VecModel::from(names)));
  }
  bridge.set_interface_index(at);
  bridge.set_pin(status.map_or("------", |status| status.pin.as_str()).into());
  let length = status.map_or(machine.pin_length, |status| status.pin_length);
  bridge.set_pin_title(format!("{length}-DIGIT ACCESS PIN").into());
  bridge.set_port(i32::from(machine.remote.port));
  bridge.set_pin_length(i32::try_from(machine.pin_length).unwrap_or(8));
  let (tries, seconds) = status.map_or((5, 60), |status| {
    (status.max_failed_attempts, status.lockout_seconds)
  });
  bridge.set_rate_limit(format!("{tries} tries / {seconds}s").into());
  bridge.set_phones(phones(status).into());
  let running = status.filter(|status| status.running);
  show_qr(&bridge, running.and_then(|status| status.qr_svg.as_deref()));
  bridge.set_revision(bridge.get_revision().wrapping_add(1));
  bridge.set_open(true);
}
