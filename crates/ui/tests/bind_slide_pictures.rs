//! Slide cards show the stage renderer's picture: only cards on screen, and only when they changed.
#![allow(clippy::unwrap_used, clippy::expect_used)]

mod support;

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use presenting_core::content::{DeckItemKind, Presentation, Section, Slide};
use presenting_core::presentations::presentation_to_deck_item;
use presenting_core::stage_host::{StageFrame, StageRenderHost, Thumbnail, WallClock};
use presenting_core::types::{
  BackgroundKind, BackgroundSource, BackgroundSpec, OutputState, Template, default_template,
};
use presenting_core::workspace::{EditModeTarget, StudioMode};
use presenting_ui::bind::Studio;
use presenting_ui::state::control::{ControlState, default_demo_deck};
use presenting_ui::{ControlWindow, EditBridge, SlidesBridge};
use serde_json::json;
use slint::ComponentHandle;
use support::FakeBackend;

/// What the renderer was asked for, and what it answers.
#[derive(Default)]
struct Log {
  cards: RefCell<Vec<(OutputState, u32)>>,
  is_loading: Cell<bool>,
  has_news: Cell<bool>,
}

impl Log {
  /// First lines of the cards drawn since the last call, in slide order.
  fn lines(&self) -> Vec<String> {
    let mut lines: Vec<_> = self.cards.take();
    lines.sort_by_key(|(state, _)| state.content.slide_number);
    let first = |(state, _): (OutputState, u32)| state.content.lines[0].clone();
    lines.into_iter().map(first).collect()
  }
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
    self.0.cards.borrow_mut().push((state.clone(), width));
    Thumbnail {
      frame: StageFrame::black(width),
      is_complete: !self.0.is_loading.get(),
    }
  }
  fn thumbnails_changed(&mut self) -> bool {
    self.0.has_news.take()
  }
}

fn set_deck(state: &mut ControlState, count: usize) {
  let slide = |i: usize| Slide {
    id: format!("s{i}"),
    lines: vec![format!("Line {i}")],
    ..Slide::default()
  };
  let mut deck = default_demo_deck();
  deck.sections = vec![Section {
    id: "v1".into(),
    label: "Verse 1".into(),
    section_type: "verse".into(),
    slides: (0..count).map(slide).collect(),
  }];
  state.active_deck = Some(deck);
}

fn named(id: &str) -> Template {
  Template {
    id: id.into(),
    ..default_template()
  }
}

/// A window whose slide panel shows `count` slides, drawn once.
fn open(count: usize) -> (ControlWindow, Rc<Studio>, Rc<Log>) {
  i_slint_backend_testing::init_no_event_loop();
  let window = ControlWindow::new().unwrap();
  let studio = Studio::new(&window, Arc::new(FakeBackend::new()));
  studio.dispatch(move |state, _| set_deck(state, count));
  let log = Rc::new(Log::default());
  studio.set_stage(Box::new(FakeStage(Rc::clone(&log))));
  draw(&window);
  (window, studio, log)
}

/// Ask for the first cards as the grid does: again only after the revision changed. The test window
/// itself draws nothing; `visible_rows` shows that only cards on screen exist.
fn draw(window: &ControlWindow) {
  thread_local!(static LAST: Cell<Option<i32>> = const { Cell::new(None) });
  let bridge = window.global::<SlidesBridge>();
  let revision = bridge.get_card_revision();
  if LAST.replace(Some(revision)) == Some(revision) {
    return;
  }
  for index in 0..6 {
    bridge.invoke_card_picture(index, 200.0, revision);
  }
}

#[test]
fn slide_pictures_are_drawn_once() {
  let (window, studio, log) = open(1000);
  assert_eq!(log.cards.borrow()[0].1, 200);
  assert_eq!(log.lines().len(), 6, "only the cards that were asked for");

  studio.dispatch(|_, _| {});
  window.invoke_slide_selected(1);
  let bridge = window.global::<SlidesBridge>();
  let card = bridge.invoke_card_picture(1, 200.0, 0);
  assert_eq!((card.size().width, card.size().height), (200, 113));
  assert_eq!(log.lines(), [""; 0], "presenting changes no card");

  bridge.invoke_card_picture(1, 250.0, 0);
  bridge.invoke_card_picture(1, 250.0, 0);
  assert_eq!(log.cards.take()[0].1, 250);
  assert_eq!(bridge.invoke_card_picture(1000, 250.0, 0).size().width, 0);
  assert_eq!(bridge.invoke_card_picture(-1, 250.0, 0).size().width, 0);
  assert_eq!(log.lines(), [""; 0]);
}

#[test]
fn slide_pictures_follow_an_edit_and_the_template() {
  let (window, studio, log) = open(6);
  assert_eq!(log.lines().len(), 6);

  studio.dispatch(|state, _| {
    let deck = state.active_deck.as_mut().unwrap();
    deck.sections[0].slides[2].lines = vec!["New words".into()];
  });
  draw(&window);
  assert_eq!(log.lines(), ["New words"], "the other cards stay");

  // The template the slide would be presented with, before any slide is live.
  studio.dispatch(|state, _| {
    state.templates = vec![named("for-verses"), named("chosen")];
    state.settings.library.default_templates.scripture = "for-verses".into();
    state.active_deck.as_mut().unwrap().kind = DeckItemKind::Bible;
  });
  draw(&window);
  let ids = |log: &Log| {
    let cards = log.cards.take();
    let ids = cards.into_iter().map(|(state, _)| state.template.id);
    ids.collect::<Vec<_>>()
  };
  assert_eq!(ids(&log), ["for-verses"; 6]);
  studio.dispatch(|state, _| state.active_template_override_id = Some("chosen".into()));
  draw(&window);
  assert_eq!(ids(&log), ["chosen"; 6]);
}

#[test]
fn slide_pictures_show_the_background_of_the_slide() {
  let (window, studio, log) = open(2);
  log.cards.take();
  let sky = BackgroundSpec {
    kind: BackgroundKind::Image,
    src: "media://sky".into(),
    fit: None,
    muted: None,
    loop_playback: None,
  };
  let spec = sky.clone();
  studio.dispatch(move |state, _| {
    let deck = state.active_deck.as_mut().unwrap();
    deck.sections[0].slides[0].background = Some(spec);
  });
  draw(&window);
  let cards = log.cards.take();
  assert_eq!(cards.len(), 1);
  let state = &cards[0].0;
  assert_eq!(state.background, Some(sky));
  assert_eq!(state.background_source, Some(BackgroundSource::Slide));
}

#[test]
fn slide_pictures_are_drawn_again_when_their_media_is_loaded() {
  let (window, studio, log) = open(3);
  log.cards.take();
  log.is_loading.set(true);
  studio.dispatch(|state, _| set_deck(state, 5)); // two new slides, the total of all changes
  draw(&window);
  assert_eq!(log.cards.take().len(), 5);
  studio.tick();
  draw(&window);
  assert_eq!(log.cards.take().len(), 0, "nothing was loaded yet");

  log.is_loading.set(false);
  log.has_news.set(true);
  studio.tick();
  draw(&window);
  assert_eq!(log.cards.take().len(), 5);
  log.has_news.set(true);
  studio.tick();
  draw(&window);
  assert_eq!(log.cards.take().len(), 0, "complete cards stay");
}

/// Ask for every card of the filmstrip, as the panel does after its revision changed.
fn draw_strip(window: &ControlWindow, count: i32) {
  let bridge = window.global::<EditBridge>();
  for index in 0..count {
    bridge.invoke_thumb_picture(index, 122.0, bridge.get_thumb_revision());
  }
}

#[test]
fn filmstrip_shows_the_slides_and_the_draft() {
  let (window, studio, log) = open(0);
  let slides: Presentation = serde_json::from_value(json!({
    "schemaVersion": 1, "slug": "p", "title": "P", "tags": [], "collections": [],
    "sections": [{"id": "s", "label": "Main", "type": "other", "slides": [
      {"id": "p1", "lines": ["One"]}, {"id": "p2", "lines": ["Two"]},
      {"id": "p3", "lines": ["Three"], "elements": [
        {"id": "own", "type": "shape", "x": 0.1, "y": 0.1, "w": 0.3, "h": 0.2, "z": 1, "style": {}}]}]}],
    "createdAt": "2026-12-20T00:00:00.000Z", "updatedAt": "2026-12-20T00:00:00.000Z"
  }))
  .unwrap();
  studio.dispatch(move |state, _| {
    state.active_deck = Some(presentation_to_deck_item(&slides));
    state.active_presentation = Some(slides);
    state.editing_slide_id = Some("p1".to_string());
    state.edit_mode_target = EditModeTarget::Slide;
    state.mode = StudioMode::Edit;
    state.settings.machine.safe_area_pct = 5.0;
  });
  let texts = |log: &Log| {
    let drawn = log.cards.take().into_iter();
    drawn
      .map(|(state, _)| state.content.lines.join("/"))
      .collect::<Vec<_>>()
  };
  log.cards.take();
  draw_strip(&window, 3);
  {
    let cards = log.cards.borrow();
    assert_eq!(cards.len(), 3);
    assert_eq!((cards[0].1, cards[0].0.safe_area_pct), (122, Some(5.0)));
    assert!(cards[0].0.content.elements.is_none());
    assert_eq!(cards[2].0.content.elements.as_ref().unwrap()[0].id, "own");
  }
  log.cards.take();
  draw_strip(&window, 3);
  assert_eq!(texts(&log), [""; 0], "drawn once");

  // The open slide shows its draft; the others stay.
  let bridge = window.global::<EditBridge>();
  let revision = bridge.get_thumb_revision();
  bridge.invoke_text_edited("text".into(), "Changed".into());
  assert_ne!(bridge.get_thumb_revision(), revision);
  draw_strip(&window, 3);
  assert_eq!(texts(&log), ["Changed"]);
  bridge.invoke_add_element("text".into());
  draw_strip(&window, 3);
  let cards = log.cards.take();
  assert_eq!(cards.len(), 1);
  assert_eq!(cards[0].0.content.elements.as_ref().unwrap().len(), 2);

  // Another slide is opened: the draft was not saved, so its card shows the stored slide again.
  bridge.invoke_slide_clicked(1);
  draw_strip(&window, 3);
  assert_eq!(texts(&log), ["One"]);

  // A picture file was loaded.
  log.is_loading.set(true);
  bridge.invoke_text_edited("text".into(), "Late".into());
  draw_strip(&window, 3);
  log.cards.take();
  log.is_loading.set(false);
  log.has_news.set(true);
  let revision = bridge.get_thumb_revision();
  studio.tick();
  assert_ne!(bridge.get_thumb_revision(), revision);
  draw_strip(&window, 3);
  assert_eq!(texts(&log), ["Late"]);
  assert_eq!(bridge.invoke_thumb_picture(9, 122.0, 0).size().width, 0);
}
