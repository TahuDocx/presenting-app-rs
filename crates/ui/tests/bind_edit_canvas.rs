//! The Edit mode canvas in the window: real pointer events move layers, guides show, and the canvas and the
//! template cards show the stage renderer's picture.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use i_slint_backend_testing::ElementHandle;
use presenting_core::content::Presentation;
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::stage_host::{StageFrame, StageRenderHost, Thumbnail, WallClock};
use presenting_core::types::{
  BackgroundKind, BackgroundSpec, LayoutElementType, OutputState, Template, TransitionKind,
  default_template,
};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::{ControlWindow, EditBridge, TemplatesBridge};
use serde_json::json;
use slint::platform::{PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model};
use support::FakeBackend;

/// What the renderer was asked to draw, and what it answers.
#[derive(Default)]
struct Log {
  drawn: RefCell<Vec<(OutputState, u32)>>,
  is_loading: Cell<bool>,
  has_news: Cell<bool>,
}

struct FakeStage(Rc<Log>);

impl StageRenderHost for FakeStage {
  fn set_state(&mut self, _state: &OutputState) {}
  fn set_clock(&mut self, _clock: WallClock) {}
  fn needs_frame(&self, _now_ms: i64) -> bool {
    false
  }
  fn render(&mut self, _now_ms: i64, width: u32) -> StageFrame {
    StageFrame::black(width)
  }
  fn render_thumbnail(&mut self, state: &OutputState, width: u32) -> Thumbnail {
    self.0.drawn.borrow_mut().push((state.clone(), width));
    Thumbnail {
      frame: StageFrame::black(width),
      is_complete: !self.0.is_loading.get(),
    }
  }
  fn thumbnails_changed(&mut self) -> bool {
    self.0.has_news.take()
  }
}

/// The window with the Template editor open on "Default Center".
fn open() -> (ControlWindow, Rc<Studio>, Rc<Log>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  window.window().set_size(LogicalSize::new(1440.0, 900.0));
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  let log = Rc::new(Log::default());
  studio.set_stage(Box::new(FakeStage(Rc::clone(&log))));
  studio.dispatch(|state, _| {
    state.mode = StudioMode::Edit;
    state.edit_mode_target = EditModeTarget::Template;
    state.settings.machine.safe_area_pct = 5.0;
  });
  (window, studio, log)
}

fn open_slide(studio: &Studio) {
  studio.dispatch(|state, _| {
    let presentation: Presentation = serde_json::from_value(json!({
      "schemaVersion": 1, "slug": "welcome", "title": "Welcome", "tags": [], "collections": [],
      "sections": [{"id": "s", "label": "Main", "type": "other",
        "slides": [{"id": "p1", "lines": ["Hello"]}]}],
      "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
    }))
    .unwrap();
    state.active_deck = Some(presentation_to_deck_item(&presentation));
    state.active_presentation = Some(presentation);
    state.edit_mode_target = EditModeTarget::Slide;
  });
}

/// A share of the title-safe part (5 %) as a window position.
fn at(window: &ControlWindow, x: f32, y: f32) -> LogicalPosition {
  let mut canvas = ElementHandle::find_by_element_id(window, "EditModePanel::canvas-touch");
  let canvas = canvas.next().expect("the canvas");
  let (from, size) = (canvas.absolute_position(), canvas.size());
  LogicalPosition::new(
    from.x + size.width * (0.05 + x * 0.9),
    from.y + size.height * (0.05 + y * 0.9),
  )
}

fn press(window: &ControlWindow, position: LogicalPosition) {
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
  window.dispatch_event(WindowEvent::PointerPressed { position, button });
}

fn go(window: &ControlWindow, position: LogicalPosition) {
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerMoved { position });
}

/// What the window does when it draws the canvas; then the timer that follows is due.
fn draw(window: &ControlWindow) {
  let bridge = window.global::<EditBridge>();
  bridge.invoke_canvas_picture(800.0, bridge.get_canvas_revision());
  i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(1));
}

fn release(window: &ControlWindow, position: LogicalPosition) {
  let button = PointerEventButton::Left;
  let window = window.window();
  window.dispatch_event(WindowEvent::PointerReleased { position, button });
}

fn click(window: &ControlWindow, label: &str) {
  let found = ElementHandle::find_by_accessible_label(window, label).next();
  let found = found.expect(label);
  let (at, size) = (found.absolute_position(), found.size());
  let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
  press(window, position);
  release(window, position);
}

fn content_place(studio: &Studio) -> [f64; 4] {
  let state = studio.state();
  let el = &state.template_draft.template.elements[0];
  [el.x, el.y, el.w, el.h]
}

#[test]
fn canvas_pointer_moves_a_layer_and_shows_the_guides() {
  let (window, studio, _log) = open();
  let bridge = window.global::<EditBridge>();
  press(&window, at(&window, 0.92, 0.86));
  go(&window, at(&window, 0.9, 0.8));
  draw(&window);
  go(&window, at(&window, 0.82, 0.76));
  assert_eq!(content_place(&studio), [0.08, 0.14, 0.74, 0.61]);
  assert_eq!(bridge.get_pos_w_pct(), 74, "the inspector follows");
  let guides: Vec<_> = bridge.get_canvas_guides().iter().collect();
  assert_eq!(guides.len(), 1);
  assert_eq!(
    (guides[0].vertical, guides[0].label.as_str()),
    (false, "75%")
  );
  assert!((guides[0].at - (0.05 + 0.75 * 0.9)).abs() < 1e-5);
  release(&window, at(&window, 0.82, 0.76));
  assert_eq!(bridge.get_canvas_guides().row_count(), 0);
  assert_eq!(studio.state().history.past.len(), 1);
  go(&window, at(&window, 0.3, 0.3));
  assert_eq!(content_place(&studio), [0.08, 0.14, 0.74, 0.61]);

  // With Snap OFF the layer goes where the pointer goes.
  click(&window, "Snap ON");
  press(&window, at(&window, 0.3, 0.3));
  go(&window, at(&window, 0.31, 0.31));
  release(&window, at(&window, 0.31, 0.31));
  let place = content_place(&studio);
  assert!((place[0] - 0.09).abs() < 0.0002 && (place[1] - 0.15).abs() < 0.0002);
}

#[test]
fn canvas_takes_one_pointer_place_per_picture() {
  let (window, studio, _log) = open();
  click(&window, "Snap ON");
  press(&window, at(&window, 0.3, 0.3));
  let x = || content_place(&studio)[0];
  let near = |want: f64| (x() - want).abs() < 0.001;
  go(&window, at(&window, 0.32, 0.3));
  assert!(near(0.1), "the first move shows at once: {}", x());
  for step in 1..=5 {
    go(&window, at(&window, 0.32 + 0.004 * step as f32, 0.3));
  }
  assert!(near(0.1), "waits for the window: {}", x());
  draw(&window);
  assert!(near(0.12), "then only the last place counts: {}", x());

  // A release does not lose the last place.
  go(&window, at(&window, 0.26, 0.3));
  release(&window, at(&window, 0.26, 0.3));
  assert!(near(0.04), "{}", x());
  assert_eq!(studio.state().history.past.len(), 1);
  draw(&window);
  assert!(near(0.04), "nothing moves after the release: {}", x());

  // A window that draws nothing, for example a minimized one, stops the drag for a moment only.
  press(&window, at(&window, 0.3, 0.3));
  go(&window, at(&window, 0.31, 0.3));
  std::thread::sleep(Duration::from_millis(110));
  go(&window, at(&window, 0.32, 0.3));
  assert!(near(0.06), "{}", x());
}

#[test]
fn canvas_names_what_is_under_the_pointer() {
  let (window, studio, _log) = open();
  let bridge = window.global::<EditBridge>();
  let spot = |x: f32, y: f32| {
    let share = |v: f32| 0.05 + v * 0.9;
    let spot = bridge.invoke_canvas_spot(share(x), share(y), 0.01, 0.01, 0);
    (spot.row, spot.shape.to_string())
  };
  assert_eq!(spot(0.5, 0.3), (0, "move".to_string()));
  assert_eq!(spot(0.01, 0.01), (-1, String::new()));
  assert_eq!(spot(0.08, 0.14), (0, "nwse".to_string()));
  assert_eq!(spot(0.92, 0.14), (0, "nesw".to_string()));
  assert_eq!(spot(0.5, 0.86), (0, "ns".to_string()));
  assert_eq!(spot(0.92, 0.5), (0, "ew".to_string()));

  open_slide(&studio);
  studio.dispatch(|state, _| {
    let id = state.slide_draft.selected_id.clone().unwrap();
    state.slide_toggle_lock(&id);
  });
  assert_eq!(spot(0.081, 0.141), (0, "locked".to_string()));
  assert!(bridge.get_canvas_boxes().row_data(0).unwrap().locked);
}

#[test]
fn canvas_right_click_opens_the_layer_menu_on_a_slide_only() {
  let (window, studio, _log) = open();
  let menu = |x: f32, y: f32| {
    let position = at(&window, x, y);
    let button = PointerEventButton::Right;
    let inner = window.window();
    inner.dispatch_event(WindowEvent::PointerMoved { position });
    inner.dispatch_event(WindowEvent::PointerPressed { position, button });
    inner.dispatch_event(WindowEvent::PointerReleased { position, button });
    window.get_context_menu_kind().to_string()
  };
  assert_eq!(menu(0.5, 0.3), "");
  open_slide(&studio);
  assert_eq!(menu(0.01, 0.01), "");
  assert_eq!(menu(0.5, 0.3), "edit-slide-layer");
}

#[test]
fn canvas_shows_a_hint_for_a_picture_layer_without_a_file() {
  let (window, studio, _log) = open();
  open_slide(&studio);
  studio.dispatch(|state, _| {
    state.slide_add_element(LayoutElementType::Image);
    state.slide_add_element(LayoutElementType::Media);
  });
  let boxes = window.global::<EditBridge>().get_canvas_boxes();
  let mut hints: Vec<String> = boxes.iter().map(|b| b.hint.to_string()).collect();
  hints.sort();
  assert_eq!(
    hints,
    ["", "Pick image in Inspector", "Pick media in Inspector"]
  );
}

#[test]
fn canvas_safe_guide_stands_at_five_percent_when_the_setting_is_zero() {
  let (window, studio, _log) = open();
  let bridge = window.global::<EditBridge>();
  let guide = || {
    (
      bridge.get_safe_guide_pct(),
      bridge.get_safe_guide_label().to_string(),
    )
  };
  assert_eq!(guide(), (5.0, "Title Safe 5%".to_string()));
  let set = |pct: f64| studio.dispatch(move |s, _| s.settings.machine.safe_area_pct = pct);
  set(0.0);
  assert_eq!(guide(), (5.0, "Title Safe 5% ref (0% active)".to_string()));
  open_slide(&studio);
  assert_eq!(guide(), (0.0, "Title Safe (0%)".to_string()));
  set(8.0);
  assert_eq!(guide(), (8.0, "Title Safe (8%)".to_string()));
}

#[test]
fn canvas_picture_shows_the_draft_over_the_live_background() {
  let (window, studio, log) = open();
  let bridge = window.global::<EditBridge>();
  // As the canvas asks: again only after the revision changed.
  let last = Cell::new(-1);
  let ask = || {
    let revision = bridge.get_canvas_revision();
    if last.replace(revision) != revision {
      let picture = bridge.invoke_canvas_picture(800.0, revision);
      assert_eq!((picture.size().width, picture.size().height), (800, 450));
    }
    log.drawn.take()
  };
  let drawn = ask();
  let (state, width) = drawn.last().unwrap();
  assert_eq!(*width, 800);
  assert_eq!(state.content.lines[1], "Was blind, but now I see");
  assert_eq!(
    state.content.copyright.as_deref(),
    Some("CCLI Song #22025 · Public Domain")
  );
  assert_eq!(state.safe_area_pct, Some(5.0));
  assert_eq!(
    state.template.transition.transition_type,
    TransitionKind::None
  );

  // Nothing new: nothing is drawn. An edit and the live slide are.
  studio.dispatch(|_, _| {});
  assert!(ask().is_empty());
  studio.dispatch(|state, _| state.template_add_element(LayoutElementType::Text));
  assert_eq!(ask()[0].0.template.elements.len(), 2);
  studio.dispatch(|state, _| {
    let output = &mut state.output.output_state;
    output.content.lines = vec!["Live words".into()];
    output.background = Some(BackgroundSpec {
      kind: BackgroundKind::Image,
      src: "media:///a.png".into(),
      fit: None,
      muted: None,
      loop_playback: None,
    });
  });
  let drawn = ask();
  assert_eq!(drawn[0].0.content.lines, ["Live words"]);
  assert_eq!(
    drawn[0].0.background.as_ref().unwrap().src,
    "media:///a.png"
  );

  // A slide shows its own lines and layers.
  open_slide(&studio);
  studio.dispatch(|state, _| state.slide_add_element(LayoutElementType::Shape));
  let drawn = ask();
  let content = &drawn.last().unwrap().0.content;
  assert_eq!(content.lines, ["Hello"]);
  assert_eq!(content.elements.as_ref().unwrap().len(), 2);

  // A picture that waited for a file is drawn again once the file is there.
  log.is_loading.set(true);
  studio.dispatch(|state, _| state.slide_add_element(LayoutElementType::Shape));
  assert_eq!(ask().len(), 1);
  log.is_loading.set(false);
  studio.tick();
  assert!(ask().is_empty());
  log.has_news.set(true);
  studio.tick();
  assert_eq!(ask().len(), 1);
}

#[test]
fn template_cards_show_their_template() {
  let (window, studio, log) = open();
  studio.dispatch(|state, _| {
    state.mode = StudioMode::Show;
    state.templates = vec![
      default_template(),
      Template {
        id: "mine".into(),
        ..default_template()
      },
    ];
  });
  let bridge = window.global::<TemplatesBridge>();
  let last = Cell::new(-1);
  let ask = || {
    let revision = bridge.get_picture_revision();
    log.drawn.take();
    if last.replace(revision) != revision {
      for index in -1..3 {
        bridge.invoke_card_picture(index, 160.0, revision);
      }
    }
    let ids = log.drawn.take().into_iter().map(|(s, _)| s.template.id);
    ids.collect::<Vec<_>>()
  };
  assert_eq!(ask(), ["default-song", "mine"]);
  studio.dispatch(|_, _| {});
  assert!(ask().is_empty());
  studio.dispatch(|state, _| state.templates[1].elements[0].x = 0.2);
  assert_eq!(ask(), ["mine"], "the other card stays");
  studio.dispatch(|state, _| state.settings.machine.safe_area_pct = 0.0);
  assert_eq!(ask().len(), 2);

  bridge.invoke_card_picture(0, 200.0, 0);
  let drawn = log.drawn.take();
  assert_eq!(drawn[0].1, 200);
  assert_eq!(
    drawn[0].0.content.lines,
    [
      "Amazing grace how sweet the sound",
      "That saved a wretch like me"
    ]
  );
  assert_eq!(
    drawn[0].0.content.copyright.as_deref(),
    Some("Public Domain")
  );
}
