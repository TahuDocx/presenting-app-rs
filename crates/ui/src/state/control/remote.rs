//! presenting_ui::state::control::remote -- Wireless remote status and settings actions.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: matches React `control-store.ts` lines 4138-4207; `load_remote_status` ignores errors silently.

use std::collections::HashMap;

use presenting_core::content::SongSummary;
use presenting_core::group_colors::TransportDirection;
use presenting_core::ports::Backend;
use presenting_core::remote_model::{
  RemoteCommand, RemoteServerStatus, resolve_remote_insert_index,
};
use presenting_core::shortcuts::ShortcutActionId;
use presenting_core::types::{OutputLayer, ShowState};

use crate::state::output::{ClearLayerTarget, PresentSlideOptions, ScreenTarget};
use crate::state::toasts::ToastTone;

use super::ControlState;

impl ControlState {
  /// Loads current wireless remote server status silently.
  pub fn load_remote_status(&mut self, be: &dyn Backend) {
    if let Ok(status) = be.get_remote_status() {
      self.remote_status = Some(status);
    }
  }

  /// Enables or disables the wireless remote server and updates status/toasts.
  pub fn set_remote_enabled(&mut self, be: &dyn Backend, enabled: bool) {
    let status = match be.set_remote_enabled(enabled) {
      Ok(status) => status,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to toggle Wireless Remote"),
          self.now_ms,
        );
        return;
      }
    };
    self.remote_status = Some(status.clone());
    self.settings.machine.remote.enabled = status.enabled;
    if let Some(error) = status.error.as_deref().filter(|msg| !msg.is_empty()) {
      self.toasts.push_toast(
        ToastTone::Error,
        "Wireless Remote failed to start",
        Some(error),
      );
    } else if status.running {
      let url_or_port = status
        .url
        .unwrap_or_else(|| format!("port {}", status.port));
      self.status_message = format!("Wireless Remote listening on {url_or_port}");
    } else {
      self.status_message = "Wireless Remote stopped".to_string();
    }
  }

  /// Regenerates the wireless remote PIN and updates status.
  pub fn regenerate_remote_pin(&mut self, be: &dyn Backend) {
    let status = match be.regenerate_remote_pin() {
      Ok(status) => status,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to regenerate remote PIN"),
          self.now_ms,
        );
        return;
      }
    };
    self.remote_status = Some(status);
    self.status_message = "Wireless Remote PIN regenerated".to_string();
  }

  /// Revokes all active wireless remote sessions and pushes an info toast.
  pub fn revoke_remote_sessions(&mut self, be: &dyn Backend) {
    let status = match be.revoke_remote_sessions() {
      Ok(status) => status,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to revoke remote sessions"),
          self.now_ms,
        );
        return;
      }
    };
    self.remote_status = Some(status);
    self.status_message = "Revoked all remote sessions".to_string();
    self
      .toasts
      .push_toast(ToastTone::Info, "Revoked all remote sessions", None);
  }

  /// Selects the network interface address used by the wireless remote server.
  pub fn select_remote_interface(&mut self, be: &dyn Backend, address: &str) {
    let status = match be.select_remote_interface(address) {
      Ok(status) => status,
      Err(err) => {
        self.toasts.report_app_error(
          be,
          &err,
          Some("Failed to select network interface"),
          self.now_ms,
        );
        return;
      }
    };
    self.remote_status = Some(status);
  }

  /// Opens or closes the wireless remote status popover.
  pub fn set_remote_popover_open(&mut self, open: bool) {
    self.remote_popover_open = open;
  }

  /// Stores an updated wireless remote status pushed from the backend.
  pub fn handle_remote_status(&mut self, status: RemoteServerStatus) {
    self.remote_status = Some(status);
  }

  /// Runs one command sent by a phone remote (React `handleRemoteCommand`).
  pub fn handle_remote_command(&mut self, be: &dyn Backend, command: &RemoteCommand) {
    match command {
      RemoteCommand::TriggerServiceItem { item_id } => {
        let known = self
          .active_playlist
          .as_ref()
          .is_some_and(|playlist| playlist.items.iter().any(|item| item.id == *item_id));
        if known {
          self.select_service_item(be, item_id, true);
        }
      }
      RemoteCommand::AddSong { slug } => {
        let mut song = self.find_remote_song(slug);
        if song.is_none() && !self.songs.iter().any(|entry| entry.slug == *slug) {
          self.load_songs(be);
          song = self.find_remote_song(slug);
        }
        let Some(song) = song else {
          self.reject_remote_add(&format!("Unknown song \"{slug}\""));
          return;
        };
        let index = self.remote_insert_index();
        self.add_song_to_service(be, &song, index);
      }
      RemoteCommand::AddPassage {
        translation_id,
        reference,
      } => match be.lookup_bible_reference(translation_id, reference) {
        Err(err) => self.reject_remote_add(&err.message),
        Ok(result) if result.verses.is_empty() => {
          self.reject_remote_add(&format!("No verses for \"{reference}\""));
        }
        Ok(result) => {
          let index = self.remote_insert_index();
          self.queue_bible_to_service(
            be,
            &result.verses,
            &result.translation_abbreviation,
            Some(&result.translation_id),
            index,
          );
        }
      },
      RemoteCommand::TimerStartPause { timer_id } => {
        if self.timers.iter().any(|timer| timer.id == *timer_id) {
          self.toggle_timer_start_pause(be, Some(timer_id), self.now_ms);
        }
      }
      RemoteCommand::TimerReset { timer_id } => {
        if self.timers.iter().any(|timer| timer.id == *timer_id) {
          self.reset_timer_by_id(be, Some(timer_id));
        }
      }
      RemoteCommand::MessageToggle => self.toggle_last_message(be),
      RemoteCommand::SetSongArrangement { slug, arrangement } => {
        self.remote_set_song_arrangement(be, slug, arrangement.as_deref());
      }
      RemoteCommand::NextSlide => self.step_slide(be, TransportDirection::Next),
      RemoteCommand::PrevSlide => self.step_slide(be, TransportDirection::Prev),
      RemoteCommand::NextGroup => self.step_slide(be, TransportDirection::NextGroup),
      RemoteCommand::JumpToSection { index } | RemoteCommand::PresentSlide { index } => {
        let Ok(slide_index) = usize::try_from(*index) else {
          return;
        };
        self.present_slide_at(be, slide_index, &PresentSlideOptions::default());
      }
      RemoteCommand::SetShowState { show_state } => match show_state {
        ShowState::Program => self.output.set_output(be, |state| {
          state.show_state = ShowState::Program;
          state.clear_held = Some(false);
        }),
        ShowState::Black => self.output.toggle_screen_override(be, ScreenTarget::Black),
        ShowState::Logo => self.output.toggle_screen_override(be, ScreenTarget::Logo),
        ShowState::Clear => self.output.toggle_clear_hold(be),
      },
      RemoteCommand::ClearLayer { layer } => {
        let target = match layer {
          OutputLayer::Bg => ClearLayerTarget::Bg,
          OutputLayer::Content => ClearLayerTarget::Content,
          OutputLayer::Message => ClearLayerTarget::Message,
          OutputLayer::Overlay => ClearLayerTarget::Overlay,
          OutputLayer::Audio => ClearLayerTarget::Audio,
        };
        self.output.clear_layer(be, target);
      }
      RemoteCommand::ClearAll => self.dispatch_shortcut_action(be, ShortcutActionId::ClearAll),
    }
  }

  /// Non-corrupt song in `songs` with this slug.
  fn find_remote_song(&self, slug: &str) -> Option<SongSummary> {
    self
      .songs
      .iter()
      .find(|song| song.slug == slug && song.corrupt != Some(true))
      .cloned()
  }

  /// Shows the error toast and status for a rejected phone add.
  fn reject_remote_add(&mut self, detail: &str) {
    self
      .toasts
      .push_toast(ToastTone::Error, "Remote add rejected", Some(detail));
    self.status_message = format!("Remote add rejected: {detail}");
  }

  /// Index a phone add lands at: after the live item, else the end, else 0 without a playlist.
  fn remote_insert_index(&self) -> Option<usize> {
    match self.active_playlist.as_ref() {
      Some(playlist) => Some(resolve_remote_insert_index(
        &playlist.items,
        self.current_service_item_id(),
      )),
      None => Some(0),
    }
  }

  /// Applies a phone's arrangement request to the open song, ignoring invalid ones.
  fn remote_set_song_arrangement(
    &mut self,
    be: &dyn Backend,
    slug: &str,
    arrangement: Option<&[String]>,
  ) {
    if self.library_lock.read_only {
      return;
    }
    let Some(song) = self.active_song.as_ref().filter(|song| song.slug == slug) else {
      return;
    };
    let Some(labels) = arrangement else {
      self.set_song_arrangement(be, slug, None);
      return;
    };
    let mut canonical: HashMap<String, String> = HashMap::new();
    for section in &song.sections {
      canonical.insert(section.label.trim().to_lowercase(), section.label.clone());
    }
    let mut normalized: Vec<String> = Vec::new();
    for label in labels {
      match canonical.get(&label.trim().to_lowercase()) {
        Some(found) => normalized.push(found.clone()),
        None => return,
      }
    }
    if !normalized.is_empty() {
      self.set_song_arrangement(be, slug, Some(&normalized));
    }
  }
}
