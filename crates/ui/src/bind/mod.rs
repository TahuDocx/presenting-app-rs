//! ui::bind -- `Studio`: runs `ControlState` actions for the Control window and redraws its panels.
//! Layer: ui  Rank: 4 (state, generated Slint component, core::ports)
//! Invariant: only `Studio::dispatch` (and `dispatch_edit` during a drag) changes the state; a panel file only maps callbacks to actions
//! (`wire`) and state to properties (`refresh`).

use std::cell::{Cell, Ref, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::{SystemTime, UNIX_EPOCH};

use presenting_core::audio::AudioPlayer;
use presenting_core::ports::Backend;
use presenting_core::stage_host::{StageRenderHost, WallClock};
use presenting_core::video::ClipPlayer;
use presenting_core::workspace::{StudioMode, WindowKind};
use slint::{ComponentHandle, Model, ModelRc, Timer, TimerMode, VecModel};

use crate::generated::UiContextMenuItem;
use crate::state::control::ControlState;
use crate::{ControlWindow, DisplayWindow};

mod audio_panel;
mod backup_dialog;
mod bible;
mod collections;
mod drag;
mod edit_canvas;
mod edit_inspector;
mod edit_menu;
mod edit_mode;
mod edit_pictures;
mod edit_template;
mod effects;
mod inspector;
mod keys;
mod layout;
mod media;
mod media_pictures;
mod media_preview;
mod menu_keys;
mod messages;
mod notices;
mod overlays;
mod presentation_dialogs;
mod presentations;
mod preview;
mod preview_menu;
mod quick_edit;
mod remote_settings;
mod service;
mod service_dialogs;
mod service_menu;
mod settings_dialog;
mod shortcuts_dialog;
mod slide_pictures;
mod slides;
mod slides_menu;
mod song_dialogs;
mod songs;
mod sound;
mod stage_menu;
mod stage_mode;
mod templates;
mod timers;
mod titlebar;
mod transfer_dialog;
mod video_host;
mod video_panel;

/// Backend shared with worker threads.
pub type SharedBackend = Arc<dyn Backend + Send + Sync>;

type Action = Box<dyn FnOnce(&mut ControlState, &dyn Backend)>;

/// Work on another thread: gives the action for its result once that is there.
type Job = Box<dyn FnMut() -> Result<Action, TryRecvError>>;

/// The Control window's state and backend; lives on the UI thread.
pub struct Studio {
  window: slint::Weak<ControlWindow>,
  state: RefCell<ControlState>,
  backend: SharedBackend,
  waiting: RefCell<VecDeque<Action>>,
  jobs: RefCell<Vec<Job>>,
  clock: Cell<fn() -> i64>,
  effects: RefCell<Option<effects::Effects>>, // `None` until `start`
  stage: RefCell<Option<preview::PreviewStage>>, // `None` until `set_stage`
  text_windows: RefCell<Vec<(WindowKind, preview::TextWindow)>>, // the open ones
  cards: RefCell<slide_pictures::SlidePictures>,
  filmstrip: RefCell<slide_pictures::SlidePictures>,
  media_pictures: RefCell<media_pictures::MediaPictures>,
  edit_pictures: RefCell<edit_pictures::EditPictures>,
  canvas_pace: edit_canvas::CanvasPace,
  sound: RefCell<Option<sound::Sound>>, // `None` until `set_sound`
  clip_timer: Timer,                    // runs only while the pane's clip moves
  video_host: RefCell<Option<video_host::VideoHost>>, // `None` until `set_video_sound`
  video_timer: Timer,                   // runs only while the sound of a service video begins
  poster: RefCell<edit_pictures::Drawn>, // first picture of the selected service video
  wanted_place: Cell<Option<f64>>,      // of a dragged seek bar, until the video goes there
  bin_timer: Timer,                     // runs while a collapsed bin waits for a second click
  me: Weak<Studio>,
}

/// Unix milliseconds now.
fn system_now_ms() -> i64 {
  SystemTime::now()
    .duration_since(UNIX_EPOCH)
    .map_or(0, |elapsed| {
      i64::try_from(elapsed.as_millis()).unwrap_or(i64::MAX)
    })
}

impl Studio {
  /// State with React's initial values, connected to every bound panel of `window`.
  ///
  /// # Side Effects
  /// Sets the window's callbacks and properties.
  #[must_use]
  pub fn new(window: &ControlWindow, backend: SharedBackend) -> Rc<Self> {
    let studio = Rc::new_cyclic(|me| Self {
      window: window.as_weak(),
      state: RefCell::new(ControlState::new()),
      backend,
      waiting: RefCell::new(VecDeque::new()),
      jobs: RefCell::new(Vec::new()),
      clock: Cell::new(system_now_ms),
      effects: RefCell::new(None),
      stage: RefCell::new(None),
      text_windows: RefCell::default(),
      cards: RefCell::default(),
      filmstrip: RefCell::default(),
      media_pictures: RefCell::default(),
      edit_pictures: RefCell::default(),
      canvas_pace: edit_canvas::CanvasPace::default(),
      sound: RefCell::new(None),
      clip_timer: Timer::default(),
      video_host: RefCell::new(None),
      video_timer: Timer::default(),
      poster: RefCell::default(),
      wanted_place: Cell::new(None),
      bin_timer: Timer::default(),
      me: me.clone(),
    });
    wire(window, &studio);
    refresh(window, &studio.state());
    studio.cards.borrow_mut().sync(&studio.state());
    studio.edit_pictures.borrow_mut().sync(&studio.state());
    studio
  }

  /// Run `action` on the state, then redraw. During another action it waits for that one to end:
  /// a file dialog inside a backend call runs its own event loop.
  ///
  /// # Side Effects
  /// Whatever `action` does; sets window properties.
  pub fn dispatch(&self, action: impl FnOnce(&mut ControlState, &dyn Backend) + 'static) {
    self.waiting.borrow_mut().push_back(Box::new(action));
    let Ok(mut state) = self.state.try_borrow_mut() else {
      return;
    };
    while let Some(next) = self.next_waiting() {
      state.now_ms = (self.clock.get())();
      state.sync_stage_draft();
      next(&mut state, self.backend.as_ref());
      if let Some(effects) = self.effects.borrow_mut().as_mut() {
        effects.run(&mut state, self.backend.as_ref());
      }
    }
    if let Some(sound) = self.sound.borrow_mut().as_mut() {
      sound.follow(&state);
    }
    if let Some(host) = self.video_host.borrow_mut().as_mut() {
      host.follow(&state);
    }
    state.sync_edit_drafts();
    state.sync_settings_draft();
    if let Some(window) = self.window.upgrade() {
      refresh(&window, &state);
      if self.cards.borrow_mut().sync(&state) {
        slide_pictures::show_again(&window);
      }
      if self.filmstrip.borrow_mut().sync_editor(&state) {
        slide_pictures::show_strip_again(&window);
      }
      let changed = self.edit_pictures.borrow_mut().sync(&state);
      edit_pictures::show_again(&window, changed);
      let poster = video_panel::poster_state(&state);
      if self.poster.borrow_mut().show(poster) {
        video_panel::show_poster_again(&window);
      }
    }
    drop(state);
    self.draw_stage();
    self.draw_text_windows();
    self.show_sound();
    self.watch_video();
  }

  /// Change only the open draft of the Edit mode or Stage mode and redraw only that panel: a full
  /// `dispatch` is too slow for every step of a drag. Call `dispatch` at the end of it.
  ///
  /// Returns true when the canvas shows something else now.
  fn dispatch_edit(&self, action: impl FnOnce(&mut ControlState)) -> bool {
    let (Ok(mut state), Some(window)) = (self.state.try_borrow_mut(), self.window.upgrade()) else {
      return false;
    };
    state.now_ms = (self.clock.get())(); // the Stage canvas shows the clock
    action(&mut state);
    if state.mode == StudioMode::Stage {
      return stage_mode::refresh(&window, &state);
    }
    edit_canvas::refresh(&window, &state);
    edit_inspector::refresh(&window, &state);
    let changed = self.edit_pictures.borrow_mut().sync(&state);
    edit_pictures::show_again(&window, changed);
    changed.canvas
  }

  /// Play sound from now on: `live` follows the output, `preview` belongs to the Media tab's pane.
  ///
  /// # Side Effects
  /// Starts the sound that is live now.
  pub fn set_sound(&self, live: Box<dyn AudioPlayer>, preview: Box<dyn AudioPlayer>) {
    self.sound.replace(Some(sound::Sound::new(live, preview)));
    self.dispatch(|_, _| {});
  }

  /// Play the sound of the service video with `player` from now on; its place is the clock for the picture.
  ///
  /// # Side Effects
  /// Starts the sound of the video that is live now.
  pub fn set_video_sound(&self, player: Box<dyn AudioPlayer>) {
    let host = video_host::VideoHost::new(player);
    self.video_host.replace(Some(host));
    self.dispatch(|_, _| {});
  }

  fn is_video_starting(&self) -> bool {
    self.video_host.try_borrow().is_ok_and(|host| {
      let host = host.as_ref();
      host.is_some_and(video_host::VideoHost::is_starting)
    })
  }

  /// Look often at the sound of the service video until it is heard: only then its place is right.
  fn watch_video(&self) {
    match (self.is_video_starting(), self.video_timer.running()) {
      (true, false) => {
        let me = self.me.clone();
        let look = move || {
          if let Some(studio) = me.upgrade() {
            studio.poll_video();
          }
        };
        self
          .video_timer
          .start(TimerMode::Repeated, preview::FRAME_TIME, look);
      }
      (false, true) => self.video_timer.stop(),
      _ => {}
    }
  }

  /// Hand over what the sound of the service video tells.
  fn poll_video(&self) {
    let next = || {
      let state = self.state.try_borrow().ok()?;
      let mut host = self.video_host.try_borrow_mut().ok()?;
      host.as_mut()?.poll(&state, (self.clock.get())())
    };
    let was_starting = self.is_video_starting();
    while let Some(report) = next() {
      self.dispatch(move |state, be| video_host::apply(state, be, report));
    }
    self.watch_video();
    if was_starting && !self.is_video_starting() {
      self.draw_stage(); // the picture waited too
    }
  }

  /// Open the collapsed bin for a previewed item of the plan once no second click can come any more.
  fn open_bin_later(&self) {
    let is_wanted = self.state.try_borrow();
    if !is_wanted.is_ok_and(|state| state.is_media_tab_wanted) {
      return;
    }
    let me = self.me.clone();
    let open = move || {
      if let Some(studio) = me.upgrade() {
        studio.dispatch(|state, be| state.show_wanted_media_tab(be));
      }
    };
    self
      .bin_timer
      .start(TimerMode::SingleShot, service::SECOND_CLICK, open);
  }

  /// First picture of the selected service video; empty without a renderer.
  fn poster_picture(&self, width: u32) -> slint::Image {
    let (Ok(mut stage), Ok(mut poster)) =
      (self.stage.try_borrow_mut(), self.poster.try_borrow_mut())
    else {
      return slint::Image::default();
    };
    let stage = stage.as_mut();
    stage.map_or_else(slint::Image::default, |stage| {
      poster.get(stage.host(), width)
    })
  }

  /// Play the videos of the Media tab's pane with `clip` from now on. Call it after `set_sound`.
  pub fn set_clip(&self, clip: Box<dyn ClipPlayer>) {
    if let Some(sound) = self.sound.borrow_mut().as_mut() {
      sound.set_clip(clip);
    }
    self.dispatch(|_, _| {});
  }

  /// Change the preview sound or the place of the live one, then show their places.
  fn with_sound(&self, change: impl FnOnce(&mut sound::Sound)) {
    if let Some(sound) = self.sound.borrow_mut().as_mut() {
      change(sound);
    }
    self.show_sound();
  }

  fn show_sound(&self) {
    let (Some(window), Ok(mut sound)) = (self.window.upgrade(), self.sound.try_borrow_mut()) else {
      return;
    };
    let Some(sound) = sound.as_mut() else {
      return;
    };
    sound.show(&window);
    audio_panel::show_place(&window, sound.live_position_sec());
    match (sound.is_moving(), self.clip_timer.running()) {
      (true, false) => {
        let me = self.me.clone();
        let again = move || {
          if let Some(studio) = me.upgrade() {
            studio.show_sound();
          }
        };
        self
          .clip_timer
          .start(TimerMode::Repeated, preview::FRAME_TIME, again);
      }
      (false, true) => self.clip_timer.stop(),
      _ => {}
    }
  }

  /// Hand over what the players reported, and move the preview's slider.
  fn poll_sound(&self) {
    let polled = self.sound.borrow_mut().as_mut().map(sound::Sound::poll);
    let (live, preview_error) = polled.unwrap_or_default();
    if let Some(event) = live {
      self.dispatch(move |state, be| sound::finish_live(state, be, event));
    }
    if let Some((name, reason)) = preview_error {
      self.dispatch(move |state, be| sound::report(state, be, &name, &reason));
    }
    self.show_sound();
  }

  /// Show the live preview and the slide cards with `host` from now on; without one they stay empty.
  ///
  /// # Side Effects
  /// Draws the first picture.
  pub fn set_stage(&self, host: Box<dyn StageRenderHost>) {
    self.stage.replace(Some(preview::PreviewStage::new(host)));
    self.draw_stage();
    self.cards.borrow_mut().clear();
    self.filmstrip.borrow_mut().clear();
    self.media_pictures.borrow_mut().clear();
    let changed = self.edit_pictures.borrow_mut().clear();
    if let Some(window) = self.window.upgrade() {
      edit_pictures::show_again(&window, changed);
      slide_pictures::show_again(&window);
      slide_pictures::show_strip_again(&window);
      media_pictures::show_again(&window);
    }
  }

  /// Show the audience output `id` (`MAIN_SCREEN_ID` or `SECOND_SCREEN_ID`) in `output` from now on, or no
  /// longer. Call it after `set_stage`.
  ///
  /// # Side Effects
  /// Draws the window's first picture.
  pub fn set_output_window(&self, id: &'static str, output: Option<&DisplayWindow>) {
    if let Some(output) = output {
      let me = self.me.clone();
      output.on_resized(move || {
        if let Some(studio) = me.upgrade() {
          studio.draw_stage();
        }
      });
    }
    if let Some(stage) = self.stage.borrow_mut().as_mut() {
      stage.set_output(id, output);
    }
    self.draw_stage();
  }

  /// Show the live texts in the window `kind` (Stage or Confidence) from now on, drawn by its own renderer,
  /// or no longer.
  ///
  /// # Side Effects
  /// Draws the window's first picture.
  pub fn set_text_window(
    &self,
    kind: WindowKind,
    window: Option<(&DisplayWindow, Box<dyn StageRenderHost>)>,
  ) {
    let mut windows = self.text_windows.borrow_mut();
    windows.retain(|(known, _)| *known != kind);
    if let Some((window, host)) = window {
      let me = self.me.clone();
      window.on_resized(move || {
        if let Some(studio) = me.upgrade() {
          studio.draw_text_windows();
        }
      });
      windows.push((kind, preview::TextWindow::new(window, host)));
    }
    drop(windows);
    self.draw_text_windows();
  }

  /// Bring the Stage and Confidence windows up to date. While an action runs, `dispatch` does it afterwards.
  fn draw_text_windows(&self) {
    let (Ok(state), Ok(mut windows)) =
      (self.state.try_borrow(), self.text_windows.try_borrow_mut())
    else {
      return;
    };
    if windows.is_empty() {
      return;
    }
    let me = self.me.clone();
    let again: Rc<dyn Fn()> = Rc::new(move || {
      if let Some(studio) = me.upgrade() {
        studio.draw_text_windows();
      }
    });
    let clock = self.wall_clock(&state);
    for (_, window) in windows.iter_mut() {
      window.show(&state.output.output_state, clock, &again);
    }
  }

  fn wall_clock(&self, state: &ControlState) -> WallClock {
    WallClock {
      epoch_ms: (self.clock.get())(),
      utc_offset_minutes: state.utc_offset_minutes,
      style: state.clock_style,
    }
  }

  /// Picture of slide card `index`, `width` pixels wide; empty without a renderer.
  fn card_picture(&self, index: usize, width: u32) -> slint::Image {
    self.picture_from(&self.cards, index, width)
  }

  /// Picture of card `index` of the filmstrip; empty without a renderer.
  fn thumb_picture(&self, index: usize, width: u32) -> slint::Image {
    self.picture_from(&self.filmstrip, index, width)
  }

  fn picture_from(
    &self,
    cards: &RefCell<slide_pictures::SlidePictures>,
    index: usize,
    width: u32,
  ) -> slint::Image {
    let (Ok(mut stage), Ok(mut cards)) = (self.stage.try_borrow_mut(), cards.try_borrow_mut())
    else {
      return slint::Image::default();
    };
    stage.as_mut().map_or_else(slint::Image::default, |stage| {
      cards.get(stage.host(), index, width)
    })
  }

  /// A picture of the Edit mode or of a template card; empty without a renderer.
  fn edit_picture(
    &self,
    draw: impl FnOnce(&mut edit_pictures::EditPictures, &mut dyn StageRenderHost) -> slint::Image,
  ) -> slint::Image {
    let (Ok(mut stage), Ok(mut pictures)) = (
      self.stage.try_borrow_mut(),
      self.edit_pictures.try_borrow_mut(),
    ) else {
      return slint::Image::default();
    };
    let stage = stage.as_mut();
    stage.map_or_else(slint::Image::default, |stage| {
      draw(&mut pictures, stage.host())
    })
  }

  /// Draw the cards again that waited for a media file, once one was loaded.
  fn refresh_cards(&self) {
    let (Ok(mut stage), Some(window)) = (self.stage.try_borrow_mut(), self.window.upgrade()) else {
      return;
    };
    let is_new = stage
      .as_mut()
      .is_some_and(|stage| stage.host().thumbnails_changed());
    drop(stage); // the pictures are asked for again
    if !is_new {
      return;
    }
    let has_waited = self.cards.borrow_mut().drop_incomplete();
    if has_waited {
      slide_pictures::show_again(&window);
    }
    let has_waited = self.filmstrip.borrow_mut().drop_incomplete();
    if has_waited {
      slide_pictures::show_strip_again(&window);
    }
    let has_waited = self.media_pictures.borrow_mut().drop_incomplete();
    if has_waited {
      media_pictures::show_again(&window);
    }
    let changed = self.edit_pictures.borrow_mut().drop_incomplete();
    edit_pictures::show_again(&window, changed);
    let has_waited = self.poster.borrow_mut().drop_incomplete();
    if has_waited {
      video_panel::show_poster_again(&window);
    }
  }

  /// Bring the preview picture up to date. While an action runs, `dispatch` does it afterwards.
  fn draw_stage(&self) {
    let (Ok(state), Ok(mut stage)) = (self.state.try_borrow(), self.stage.try_borrow_mut()) else {
      return;
    };
    if let (Some(window), Some(stage)) = (self.window.upgrade(), stage.as_mut()) {
      let me = self.me.clone();
      stage.host().set_clock(self.wall_clock(&state));
      let again: Rc<dyn Fn()> = Rc::new(move || {
        if let Some(studio) = me.upgrade() {
          studio.draw_stage();
        }
      });
      let output = &state.output.output_state;
      let held = self.video_host.try_borrow().ok();
      let held = held.and_then(|host| host.as_ref()?.hold(output));
      let output = held.as_ref().unwrap_or(output);
      stage.show(&window, output, state.preview_screen(), &again);
    }
  }

  fn next_waiting(&self) -> Option<Action> {
    self.waiting.borrow_mut().pop_front()
  }

  /// Load everything and keep outputs, phones and the recovery file in step from now on.
  pub fn start(&self) {
    self.effects.replace(Some(effects::Effects::default()));
    self.dispatch(|state, be| state.initialize_studio(be));
  }

  /// Run `work` on its own thread; a later `tick` gives its result to `done` on the UI thread.
  ///
  /// # Side Effects
  /// Starts a thread; ending the app does not wait for it.
  pub fn background<T: Send + 'static>(
    &self,
    work: impl FnOnce(&dyn Backend) -> T + Send + 'static,
    done: impl FnOnce(&mut ControlState, &dyn Backend, T) + 'static,
  ) {
    let (sender, receiver) = mpsc::channel();
    let backend = self.backend();
    std::thread::spawn(move || sender.send(work(backend.as_ref())));
    let mut done = Some(done);
    self.jobs.borrow_mut().push(Box::new(move || {
      let result = receiver.try_recv()?;
      let done = done.take().ok_or(TryRecvError::Disconnected)?;
      Ok(Box::new(move |state, be| done(state, be, result)))
    }));
  }

  /// Transcode `media_id` to MP4 on its own thread, with a running job in the state meanwhile.
  pub fn transcode_media(&self, media_id: String, keep_original: bool) {
    let id = media_id.clone();
    self.dispatch(move |state, _| state.begin_transcode(&id));
    let id = media_id.clone();
    self.background(
      move |be| be.transcode_media(&id, Some(keep_original)),
      move |state, be, result| state.finish_transcode(be, &media_id, result),
    );
  }

  /// Hand over the results of finished jobs; a job whose thread panicked is dropped.
  fn collect_jobs(&self) {
    let mut ready = Vec::new();
    self.jobs.borrow_mut().retain_mut(|job| match job() {
      Ok(action) => {
        ready.push(action);
        false
      }
      Err(error) => error == TryRecvError::Empty,
    });
    for action in ready {
      self.dispatch(action);
    }
  }

  /// Work that waits for time to pass; the window calls it four times a second.
  pub fn tick(self: &Rc<Self>) {
    self.collect_jobs();
    self.poll_sound();
    self.poll_video();
    self.draw_stage(); // a picture may have been loaded, or a timer shows another second
    self.draw_text_windows();
    self.refresh_cards();
    let now_ms = (self.clock.get())();
    if let (Some(window), Ok(state)) = (self.window.upgrade(), self.state.try_borrow()) {
      timers::tick(&window, &state, now_ms); // running timers redraw; nothing goes to the backend
      stage_mode::tick(&window, &state, now_ms);
      inspector::tick(&window, &state, now_ms);
      if self.wanted_place.get().is_none() {
        video_panel::tick(&window, &state, now_ms);
      }
      let changed = self.edit_pictures.borrow_mut().tick();
      edit_pictures::show_again(&window, changed);
    }
    let due = self.state.try_borrow().is_ok_and(|state| {
      let effects = self.effects.borrow();
      effects.as_ref().is_some_and(|e| e.is_due(&state, now_ms))
    });
    if due {
      let studio = Rc::clone(self);
      self.dispatch(move |state, be| {
        if let Some(effects) = studio.effects.borrow_mut().as_mut() {
          effects.tick(state, be);
        }
      });
    }
  }

  /// The current state, for tests and for reading inside a callback; never keep it over a `dispatch`.
  #[must_use]
  pub fn state(&self) -> Ref<'_, ControlState> {
    self.state.borrow()
  }

  /// The backend, for work on another thread.
  #[must_use]
  pub fn backend(&self) -> SharedBackend {
    Arc::clone(&self.backend)
  }

  /// Replace the clock; tests use a fixed time.
  pub fn set_clock(&self, clock: fn() -> i64) {
    self.clock.set(clock);
  }
}

/// Show `rows` in `current`, touching only rows that differ, so scroll and open editors stay.
/// Returns a model to set when `current` cannot be changed in place (the property's first value).
#[must_use]
pub fn sync_rows<T: Clone + PartialEq + 'static>(
  current: &ModelRc<T>,
  rows: Vec<T>,
) -> Option<ModelRc<T>> {
  let Some(model) = current.as_any().downcast_ref::<VecModel<T>>() else {
    return Some(ModelRc::new(VecModel::from(rows)));
  };
  while model.row_count() > rows.len() {
    model.remove(model.row_count() - 1);
  }
  for (index, row) in rows.into_iter().enumerate() {
    match model.row_data(index) {
      Some(old) if old == row => {}
      Some(_) => model.set_row_data(index, row),
      None => model.push(row),
    }
  }
  None
}

/// Context menu of one kind of row: React's items for that row, and what an item does.
struct RowMenu {
  kind: &'static str,
  items: fn(&ControlState, i32) -> Vec<UiContextMenuItem>,
  run: fn(&mut ControlState, &dyn Backend, i32, &str),
}

/// Menus of the bound panels; the index is the row under the pointer, -1 for none.
const ROW_MENUS: &[RowMenu] = &[
  // One `<panel>::MENU,` line per panel.
  stage_menu::MENU,
  timers::MENU,
  messages::MENU,
  edit_menu::SLIDE_LAYER,
  edit_menu::TEMPLATE_LAYER,
  edit_menu::SLIDE_THUMB,
  edit_menu::ADD_ELEMENT,
  bible::MENU,
  preview_menu::MENU,
  slides_menu::MENU,
  media::MENU,
  presentations::MENU,
  songs::MENU,
  service_menu::MENU,
  templates::MENU,
];

fn row_menu(kind: &str) -> Option<&'static RowMenu> {
  ROW_MENUS.iter().find(|menu| menu.kind == kind)
}

/// Fill a menu when it opens and run the chosen item.
fn wire_row_menus(window: &ControlWindow, studio: &Rc<Studio>) {
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  window.on_context_menu_opening(move |kind, index| {
    if let (Some(menu), Some(window)) = (row_menu(&kind), weak.upgrade())
      && let Ok(state) = st.state.try_borrow()
    {
      let items = (menu.items)(&state, index);
      window.set_context_menu_items(ModelRc::new(VecModel::from(items)));
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  window.on_menu_action(move |id| {
    if let Some(window) = weak.upgrade()
      && let Some(menu) = row_menu(&window.get_context_menu_kind())
    {
      let index = window.get_context_menu_index();
      st.dispatch(move |state, be| (menu.run)(state, be, index, &id));
    }
  });
}

/// Connect every bound panel's callbacks.
fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  wire_row_menus(window, studio);
  collections::wire(window, studio);
  drag::wire(window, studio);
  keys::wire(window, studio);
  menu_keys::wire(window);
  layout::wire(window, studio);
  notices::wire(window, studio);
  overlays::wire(window, studio);
  service::wire(window, studio);
  service_dialogs::wire(window, studio);
  shortcuts_dialog::wire(window, studio);
  settings_dialog::wire(window, studio);
  remote_settings::wire(window, studio);
  slides::wire(window, studio);
  video_panel::wire(window, studio);
  audio_panel::wire(window, studio);
  slide_pictures::wire(window, studio);
  preview::wire(window, studio);
  inspector::wire(window, studio);
  songs::wire(window, studio);
  song_dialogs::wire(window, studio);
  quick_edit::wire(window, studio);
  presentations::wire(window, studio);
  presentation_dialogs::wire(window, studio);
  media::wire(window, studio);
  backup_dialog::wire(window, studio);
  transfer_dialog::wire(window, studio);
  bible::wire(window, studio);
  timers::wire(window, studio);
  messages::wire(window, studio);
  templates::wire(window, studio);
  media_pictures::wire(window, studio);
  media_preview::wire(window, studio);
  sound::wire(window, studio);
  edit_canvas::wire(window, studio);
  edit_pictures::wire(window, studio);
  edit_inspector::wire(window, studio);
  edit_mode::wire(window, studio);
  edit_template::wire(window, studio);
  stage_mode::wire(window, studio);
  titlebar::wire(window, studio);
}

/// Copy the state to every bound panel's properties.
fn refresh(window: &ControlWindow, state: &ControlState) {
  collections::refresh(window);
  layout::refresh(window, state);
  notices::refresh(window, state);
  overlays::refresh(window, state);
  service::refresh(window, state);
  service_dialogs::refresh(window);
  shortcuts_dialog::refresh(window, state);
  settings_dialog::refresh(window, state);
  remote_settings::refresh(window, state);
  slides::refresh(window, state);
  video_panel::refresh(window, state);
  audio_panel::refresh(window, state);
  preview::refresh(window, state);
  inspector::refresh(window, state);
  songs::refresh(window, state);
  song_dialogs::refresh(window, state);
  quick_edit::refresh(window, state);
  presentations::refresh(window, state);
  presentation_dialogs::refresh(window, state);
  media::refresh(window, state);
  backup_dialog::refresh(window, state);
  transfer_dialog::refresh(window, state);
  bible::refresh(window, state);
  timers::refresh(window, state);
  messages::refresh(window, state);
  templates::refresh(window, state);
  media_preview::refresh(window, state);
  edit_canvas::refresh(window, state);
  edit_inspector::refresh(window, state);
  edit_mode::refresh(window, state);
  edit_template::refresh(window, state);
  let _ = stage_mode::refresh(window, state);
  titlebar::refresh(window, state);
}
