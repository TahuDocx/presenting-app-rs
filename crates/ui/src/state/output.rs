//! presenting_ui::state::output -- Control-window authoritative `OutputState` store.
//! Layer: ui  Rank: 3 (pure state; `core` types and `core::ports` only; no Slint, services, or std::fs)
//! Invariant: Every live mutation increments `rev` by 1 and broadcasts `OutputState` one-way via `OutputPort`.

use presenting_core::ports::output::OutputPort;
use presenting_core::types::{
  AudioStatus, BackgroundPriority, BackgroundSource, BackgroundSpec, InitialOutputMode,
  LayerClearedFlags, OutputDeckArrangement, OutputDeckSection, OutputState, ShowState,
  SlideContent, StageLayout, Template, TickerState, TimerState, VideoPlaybackState,
  create_initial_output_state, extract_slide_background,
};

/// Screen override target for [`OutputStore::toggle_screen_override`] and [`OutputStore::set_screen_override`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenTarget {
  /// Normal program output (or `Clear` when Clear hold is active).
  Program,
  /// Black screen override.
  Black,
  /// Logo screen override.
  Logo,
}

/// Options controlling slide presentation and background updates (`PresentSlideOptions` in TS).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PresentSlideOptions {
  /// Release an active Clear hold back to `Program`.
  pub release_clear: bool,
  /// Optional template override for the presented slide.
  pub template: Option<Template>,
  /// Optional upcoming service item title.
  pub next_item_title: Option<String>,
  /// Optional deck section jump targets for wireless remotes.
  pub deck_sections: Option<Vec<OutputDeckSection>>,
  /// Optional song arrangement metadata (`Some(None)` clears, `None` leaves unchanged).
  pub deck_arrangement: Option<Option<OutputDeckArrangement>>,
}

/// Target layer for [`OutputStore::clear_layer`] (`ClearLayerTarget` in TS).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearLayerTarget {
  /// Clear background layer.
  Bg,
  /// Clear foreground slide content layer.
  Content,
  /// Clear message ticker/alert layer.
  Message,
  /// Clear overlay/props layer.
  Overlay,
  /// Clear audio playback layer.
  Audio,
  /// Clear all output layers and stop active video/audio.
  All,
}

/// Control-owned store holding the authoritative [`OutputState`].
#[derive(Debug)]
pub struct OutputStore {
  /// Authoritative output state broadcast to secondary windows and remotes.
  pub output_state: OutputState,
}

fn initial_output_state() -> OutputState {
  let mut state = create_initial_output_state(
    BackgroundPriority::Slide,
    None,
    None,
    Some(InitialOutputMode::Black),
    0.0,
  );
  // Match React `createInitialOutputState`: `clearHeld` starts unset until explicitly toggled/set.
  state.clear_held = None;
  state
}

impl OutputStore {
  /// Creates a new `OutputStore` initialized with default output state.
  #[must_use]
  pub fn new() -> Self {
    Self {
      output_state: initial_output_state(),
    }
  }

  /// Applies an arbitrary patch to `output_state`, increments `rev`, and broadcasts via `be`.
  pub fn set_output(&mut self, be: &dyn OutputPort, patch: impl FnOnce(&mut OutputState)) {
    patch(&mut self.output_state);
    self.output_state.rev += 1;
    let _ = be.broadcast_output(&self.output_state);
  }

  /// Sets `show_state` (updating `clear_held` for `Clear`/`Program`), increments `rev`, and broadcasts.
  pub fn set_show_state(&mut self, be: &dyn OutputPort, show_state: ShowState) {
    self.set_output(be, |state| {
      state.show_state = show_state;
      match show_state {
        ShowState::Clear => state.clear_held = Some(true),
        ShowState::Program => state.clear_held = Some(false),
        ShowState::Black | ShowState::Logo => {}
      }
    });
  }

  /// Presents `content` (and optional `next_preview`) according to `options`, increments `rev`, and broadcasts.
  pub fn present_slide(
    &mut self,
    be: &dyn OutputPort,
    content: SlideContent,
    next_preview: Option<SlideContent>,
    options: &PresentSlideOptions,
  ) {
    self.set_output(be, |state| {
      let prev_clear = state
        .clear_held
        .unwrap_or(state.show_state == ShowState::Clear);
      let is_black_or_logo = matches!(state.show_state, ShowState::Black | ShowState::Logo);
      let next_clear_held = if is_black_or_logo {
        prev_clear
      } else {
        prev_clear && !options.release_clear
      };
      let next_show_state = if is_black_or_logo {
        state.show_state
      } else if next_clear_held {
        ShowState::Clear
      } else {
        ShowState::Program
      };

      if let Some(template) = &options.template {
        state.template = template.clone();
      }
      let slide_bg = extract_slide_background(&content, &state.template);
      let keep_active_media_bg = slide_bg.is_some()
        && state.background_priority == BackgroundPriority::Media
        && state.background.is_some()
        && state.background_source == Some(BackgroundSource::Media);

      if !keep_active_media_bg && let Some(bg) = slide_bg {
        state.background = Some(bg);
        state.background_source = Some(BackgroundSource::Slide);
      }

      state.show_state = next_show_state;
      state.clear_held = Some(next_clear_held);
      state.idle_output = Some(None);
      state.video_playback = Some(None);
      state.cleared.bg = false;
      state.cleared.content = false;
      state.content = content;
      state.next_preview = next_preview;
      state.next_item_title = options.next_item_title.clone();
      if let Some(deck_sections) = &options.deck_sections {
        state.deck_sections = Some(deck_sections.clone());
      }
      if let Some(deck_arrangement) = &options.deck_arrangement {
        state.deck_arrangement = Some(deck_arrangement.clone());
      }
    });
  }

  /// Sets or clears the media background according to `options`, increments `rev`, and broadcasts.
  pub fn set_background(
    &mut self,
    be: &dyn OutputPort,
    background: Option<BackgroundSpec>,
    options: &PresentSlideOptions,
  ) {
    self.set_output(be, |state| {
      let prev_clear = state
        .clear_held
        .unwrap_or(state.show_state == ShowState::Clear);
      let is_black_or_logo = matches!(state.show_state, ShowState::Black | ShowState::Logo);
      let should_release_clear = background.is_some() && options.release_clear && !is_black_or_logo;
      let next_clear_held = if should_release_clear {
        false
      } else {
        prev_clear
      };
      let next_show_state = if is_black_or_logo {
        state.show_state
      } else if next_clear_held {
        ShowState::Clear
      } else {
        ShowState::Program
      };

      state.show_state = next_show_state;
      state.clear_held = Some(next_clear_held);
      if background.is_some() {
        state.idle_output = Some(None);
      }
      state.background_source = if background.is_some() {
        Some(BackgroundSource::Media)
      } else {
        None
      };
      state.background = background;
      state.cleared.bg = true;
    });
  }

  /// Sets the empty-background fallback, increments `rev`, and broadcasts.
  pub fn set_empty_background(
    &mut self,
    be: &dyn OutputPort,
    empty_background: Option<BackgroundSpec>,
  ) {
    self.set_output(be, |state| {
      state.empty_background = empty_background;
    });
  }

  /// Sets the slide-vs-media background priority, increments `rev`, and broadcasts.
  pub fn set_background_priority(&mut self, be: &dyn OutputPort, priority: BackgroundPriority) {
    self.set_output(be, |state| {
      state.background_priority = priority;
    });
  }

  /// Clears the specified output `target` layer, increments `rev`, and broadcasts.
  pub fn clear_layer(&mut self, be: &dyn OutputPort, target: ClearLayerTarget) {
    self.set_output(be, |state| match target {
      ClearLayerTarget::Bg => {
        state.background = None;
        state.background_source = None;
        state.cleared.bg = true;
      }
      ClearLayerTarget::Content => {
        state.cleared.content = true;
      }
      ClearLayerTarget::Message => {
        state.cleared.message = true;
      }
      ClearLayerTarget::Overlay => {
        state.cleared.overlay = true;
      }
      ClearLayerTarget::Audio => {
        state.cleared.audio = true;
        state.audio.status = AudioStatus::Idle;
      }
      ClearLayerTarget::All => {
        state.background = None;
        state.background_source = None;
        state.video_playback = Some(None);
        state.audio.status = AudioStatus::Idle;
        state.cleared = LayerClearedFlags {
          bg: true,
          content: true,
          message: true,
          overlay: true,
          audio: true,
        };
      }
    });
  }

  /// Toggles Clear hold on/off (stopping live video when turning on), increments `rev`, and broadcasts.
  pub fn toggle_clear_hold(&mut self, be: &dyn OutputPort) {
    self.set_output(be, |state| {
      let next_clear = !state
        .clear_held
        .unwrap_or(state.show_state == ShowState::Clear);
      // Turning Clear on stops any live service video; turning it off never restores one.
      if next_clear {
        state.video_playback = Some(None);
      }
      state.clear_held = Some(next_clear);
      if !matches!(state.show_state, ShowState::Black | ShowState::Logo) {
        state.show_state = if next_clear {
          ShowState::Clear
        } else {
          ShowState::Program
        };
      }
    });
  }

  /// Toggles Black/Logo screen override (mutually exclusive; returns to `Clear`/`Program` when toggled off).
  pub fn toggle_screen_override(&mut self, be: &dyn OutputPort, target: ScreenTarget) {
    self.set_output(be, |state| {
      let is_clear = state
        .clear_held
        .unwrap_or(state.show_state == ShowState::Clear);
      let target_show = match target {
        ScreenTarget::Program => ShowState::Program,
        ScreenTarget::Black => ShowState::Black,
        ScreenTarget::Logo => ShowState::Logo,
      };
      state.clear_held = Some(is_clear);
      state.show_state = if state.show_state == target_show {
        if is_clear {
          ShowState::Clear
        } else {
          ShowState::Program
        }
      } else {
        target_show
      };
    });
  }

  /// Sets the screen override `target` (`Program` respects active Clear hold), increments `rev`, and broadcasts.
  pub fn set_screen_override(&mut self, be: &dyn OutputPort, target: ScreenTarget) {
    self.set_output(be, |state| {
      let is_clear = state
        .clear_held
        .unwrap_or(state.show_state == ShowState::Clear);
      state.clear_held = Some(is_clear);
      state.show_state = match target {
        ScreenTarget::Program => {
          if is_clear {
            ShowState::Clear
          } else {
            ShowState::Program
          }
        }
        ScreenTarget::Black => ShowState::Black,
        ScreenTarget::Logo => ShowState::Logo,
      };
    });
  }

  /// Sets or clears live service `video` playback (a `Some` video also clears `idle_output`), increments `rev`, and broadcasts.
  pub fn set_video_playback(&mut self, be: &dyn OutputPort, video: Option<VideoPlaybackState>) {
    self.set_output(be, |state| {
      if video.is_some() {
        state.idle_output = Some(None);
      }
      state.video_playback = Some(video);
    });
  }

  /// Sets or clears `logo_media`, increments `rev`, and broadcasts.
  pub fn set_logo_media(&mut self, be: &dyn OutputPort, logo_media: Option<BackgroundSpec>) {
    self.set_output(be, |state| {
      state.logo_media = Some(logo_media);
    });
  }

  /// Sets or clears `idle_output`, increments `rev`, and broadcasts.
  pub fn set_idle_output(&mut self, be: &dyn OutputPort, idle_output: Option<InitialOutputMode>) {
    self.set_output(be, |state| {
      state.idle_output = Some(idle_output);
    });
  }

  /// Sets the active `template`, increments `rev`, and broadcasts.
  pub fn set_template(&mut self, be: &dyn OutputPort, template: Template) {
    self.set_output(be, |state| {
      state.template = template;
    });
  }

  /// Sets the active `stage_layout`, increments `rev`, and broadcasts.
  pub fn set_stage_layout(&mut self, be: &dyn OutputPort, stage_layout: StageLayout) {
    self.set_output(be, |state| {
      state.stage_layout = Some(stage_layout);
    });
  }

  /// Sets the active `timers`, increments `rev`, and broadcasts.
  pub fn set_timers(&mut self, be: &dyn OutputPort, timers: Vec<TimerState>) {
    self.set_output(be, |state| {
      state.timers = timers;
    });
  }

  /// Sets or removes the message; a clear of its layer stays.
  pub fn set_message(&mut self, be: &dyn OutputPort, message: Option<TickerState>) {
    self.set_output(be, |state| {
      state.message = message;
    });
  }

  /// Shows `message` and takes back a clear of the message layer, in one broadcast.
  pub fn show_message(&mut self, be: &dyn OutputPort, message: TickerState) {
    self.set_output(be, |state| {
      state.message = Some(message);
      state.cleared.message = false;
    });
  }

  /// Sets `timers` and takes back a clear of the overlay layer, in one broadcast.
  pub fn show_timers(&mut self, be: &dyn OutputPort, timers: Vec<TimerState>) {
    self.set_output(be, |state| {
      state.timers = timers;
      state.cleared.overlay = false;
    });
  }

  /// Sets `deck_sections` (and optionally `deck_arrangement`); skips broadcast when unchanged.
  ///
  /// `deck_arrangement`: `None` = argument not passed; `Some(None)` = explicit `null`.
  pub fn set_deck_sections(
    &mut self,
    be: &dyn OutputPort,
    deck_sections: Vec<OutputDeckSection>,
    deck_arrangement: Option<Option<OutputDeckArrangement>>,
  ) {
    let prev = self.output_state.deck_sections.as_deref().unwrap_or(&[]);
    let sections_same = prev.len() == deck_sections.len()
      && prev.iter().zip(deck_sections.iter()).all(|(a, b)| {
        a.index == b.index
          && a.label == b.label
          && a.section_type == b.section_type
          && a.color_css == b.color_css
          && a.active == b.active
      });

    let prev_arr = self
      .output_state
      .deck_arrangement
      .as_ref()
      .and_then(Option::as_ref);
    let arrangement_same = match &deck_arrangement {
      None => true,
      Some(next_opt) => match (prev_arr, next_opt.as_ref()) {
        (None, None) => true,
        (Some(prev_a), Some(next_a)) => {
          prev_a.song_slug == next_a.song_slug
            && prev_a.song_title == next_a.song_title
            && prev_a.has_custom_arrangement == next_a.has_custom_arrangement
            && prev_a.read_only.unwrap_or(false) == next_a.read_only.unwrap_or(false)
            && prev_a.order == next_a.order
            && prev_a.available_sections.len() == next_a.available_sections.len()
            && prev_a
              .available_sections
              .iter()
              .zip(next_a.available_sections.iter())
              .all(|(a, b)| {
                a.label == b.label && a.section_type == b.section_type && a.color_css == b.color_css
              })
        }
        _ => false,
      },
    };

    if sections_same && arrangement_same {
      return;
    }

    self.set_output(be, |state| {
      state.deck_sections = Some(deck_sections);
      if let Some(arr) = deck_arrangement {
        state.deck_arrangement = Some(arr);
      }
    });
  }

  /// Sets `safe_area_pct` clamped to `0.0..=15.0` (non-finite maps to `0.0`), increments `rev`, and broadcasts.
  pub fn set_safe_area_pct(&mut self, be: &dyn OutputPort, safe_area_pct: f64) {
    let finite = if safe_area_pct.is_finite() {
      safe_area_pct
    } else {
      0.0
    };
    let clamped = finite.clamp(0.0, 15.0);
    self.set_output(be, |state| {
      state.safe_area_pct = Some(clamped);
    });
  }

  /// Resets `output_state` to its initial value without bumping `rev` or broadcasting.
  pub fn reset_output(&mut self) {
    self.output_state = initial_output_state();
  }
}

impl Default for OutputStore {
  fn default() -> Self {
    Self::new()
  }
}
