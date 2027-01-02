//! ui::bind::effects -- work that follows a state change (React `ControlRoot.tsx` `useEffect`s).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: each effect runs only when one of its inputs changed.

use presenting_core::content::{DeckItem, DeckItemKind, Song};
use presenting_core::group_colors::{
  SectionTypeDef, build_output_deck_arrangement, build_output_deck_sections,
  build_remote_deck_snapshot,
};
use presenting_core::ports::Backend;
use presenting_core::remote_model::build_remote_service_snapshot;
use presenting_core::service::ServicePlaylist;
use presenting_core::workspace::WindowsOpenState;

use crate::state::control::ControlState;

/// React waits this long after the last change before it saves the recovery session.
const RECOVERY_DELAY_MS: i64 = 350;

#[derive(PartialEq)]
struct DeckInputs {
  deck: Option<DeckItem>,
  song: Option<Song>,
  section_types: Vec<SectionTypeDef>,
  slide: Option<usize>,
  read_only: bool,
}

#[derive(PartialEq)]
struct RecoveryInputs {
  ready: bool,
  rev: u64,
  playlist: Option<String>,
  item: Option<String>,
  slide: Option<usize>,
}

/// Inputs of the last run.
#[derive(Default)]
pub(super) struct Effects {
  deck: Option<DeckInputs>,
  service: Option<(Option<ServicePlaylist>, Option<String>)>,
  recovery: Option<RecoveryInputs>,
  recovery_due_ms: Option<i64>,
  windows: WindowsOpenState,
}

impl Effects {
  /// Run every effect whose inputs changed since the last call.
  pub(super) fn run(&mut self, state: &mut ControlState, be: &dyn Backend) {
    if state.has_checked_recovery {
      state.sync_screen_look(be); // not before templates and media are loaded
    }
    self.read_displays(state, be);
    self.publish_deck(state, be);
    self.publish_service(state, be);
    self.plan_recovery(state);
  }

  /// Whether `tick` has work at `now_ms`.
  pub(super) fn is_due(&self, state: &ControlState, now_ms: i64) -> bool {
    let due = |at: Option<i64>| at.is_some_and(|at| at <= now_ms);
    due(self.recovery_due_ms)
      || due(state.playlist_runtime.timer_due_at_ms)
      || state.clicker_ignored_visible
  }

  /// Run the timed work that is due.
  pub(super) fn tick(&mut self, state: &mut ControlState, be: &dyn Backend) {
    state.tick_playlist_autosave(be);
    state.tick_clicker_flash(state.now_ms);
    if self.recovery_due_ms.is_some_and(|at| at <= state.now_ms) {
      self.recovery_due_ms = None;
      state.save_recovery_snapshot_now(be);
    }
  }

  /// Read the connected displays again when a window opens or closes while one is open (`TitleBar.tsx`).
  fn read_displays(&mut self, state: &mut ControlState, be: &dyn Backend) {
    let open = state.outputs_open;
    if open == self.windows {
      return;
    }
    self.windows = open;
    if open.output || open.second || open.stage || open.confidence {
      state.load_displays(be);
    }
  }

  fn publish_deck(&mut self, state: &mut ControlState, be: &dyn Backend) {
    let inputs = DeckInputs {
      deck: state.active_deck.clone(),
      song: state.active_song.clone(),
      section_types: state.section_types.clone(),
      slide: state.active_slide_index,
      read_only: state.library_lock.read_only,
    };
    if self.deck.as_ref() == Some(&inputs) {
      return;
    }
    let deck = inputs.deck.as_ref();
    let sections = build_output_deck_sections(deck, &inputs.section_types, inputs.slide);
    let song = inputs
      .song
      .as_ref()
      .filter(|song| deck.is_some_and(|d| d.kind == DeckItemKind::Song && d.id == song.slug));
    let arrangement = build_output_deck_arrangement(song, &inputs.section_types, inputs.read_only);
    state
      .output
      .set_deck_sections(be, sections, Some(arrangement));
    let snapshot = build_remote_deck_snapshot(deck, &inputs.section_types, inputs.slide);
    // React ignores the result: phones simply keep the older list.
    let _ = be.publish_remote_deck(snapshot.as_ref());
    self.deck = Some(inputs);
  }

  fn publish_service(&mut self, state: &ControlState, be: &dyn Backend) {
    let inputs = (
      state.active_playlist.clone(),
      state.current_service_item_id().map(str::to_string),
    );
    if self.service.as_ref() == Some(&inputs) {
      return;
    }
    let snapshot = build_remote_service_snapshot(inputs.0.as_ref(), inputs.1.as_deref());
    let _ = be.publish_remote_service(&snapshot);
    self.service = Some(inputs);
  }

  fn plan_recovery(&mut self, state: &ControlState) {
    let inputs = RecoveryInputs {
      ready: state.has_checked_recovery && state.recovery_snapshot.is_none(),
      rev: state.output.output_state.rev,
      playlist: state.active_playlist.as_ref().map(|p| p.id.clone()),
      item: state.active_service_item_id.clone(),
      slide: state.active_slide_index,
    };
    if self.recovery.as_ref() == Some(&inputs) {
      return;
    }
    let wanted = inputs.ready && (inputs.rev != 0 || inputs.playlist.is_some());
    self.recovery_due_ms = wanted.then_some(state.now_ms + RECOVERY_DELAY_MS);
    self.recovery = Some(inputs);
  }
}
