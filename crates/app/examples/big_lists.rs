//! Bench: how long the window does not respond when a panel opens with 1000 rows (real backend on an
//! empty temporary library, real window).
//! Run: `cargo run -p presenting-app --example big_lists [-- <rows> [<slides per section>]]`; about
//! 20 seconds.
#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::cell::Cell;
use std::net::Ipv4Addr;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presenting_app::backend::desktop::NativeShell;
use presenting_app::backend::{AppBackend, BackendOptions};
use presenting_core::content::{PresentationSummary, Section, Slide, SongSummary};
use presenting_core::types::{Template, default_template};
use presenting_core::workspace::BottomBinTabId;
use presenting_stage::renderer::StageRenderer;
use presenting_ui::bind::SharedBackend;
use presenting_ui::state::control::{ControlState, ViewMode, default_demo_deck};
use presenting_ui::{ControlHandle, ControlWindow};
use serde_json::{from_value, json};
use slint::{ComponentHandle, Timer, TimerMode};

const STEP: Duration = Duration::from_millis(700);

fn ms(time: Duration) -> f64 {
  time.as_secs_f64() * 1000.0
}

/// What fills a list, and what opens it.
struct Case {
  name: &'static str,
  fill: fn(&mut ControlState, usize),
  tab: Option<i32>, // `None`: the panel is always visible, so filling it is opening it
}

const CASES: [Case; 8] = [
  Case {
    name: "empty tab",
    fill: |_, _| {},
    tab: Some(5),
  },
  Case {
    name: "songs",
    fill: |s, n| s.songs = (0..n).map(song).collect(),
    tab: Some(0),
  },
  Case {
    name: "presentations",
    fill: |s, n| s.presentations = (0..n).map(presentation).collect(),
    tab: Some(1),
  },
  Case {
    name: "media",
    fill: |s, n| {
      s.media_items = (0..n)
        .map(|i| {
          from_value(json!({
            "id": format!("m{i}"), "name": format!("Clip {i}.png"), "filePath": format!("C:/m/{i}.png"),
            "kind": "image", "collections": [], "sizeBytes": 1, "codecStatus": "native",
            "addedAt": "2026-12-20T00:00:00.000Z", "mediaUrl": "", "isOutsideMediaFolder": false,
            "missingOnDisk": false,
          }))
          .unwrap()
        })
        .collect();
    },
    tab: Some(2),
  },
  Case {
    name: "templates",
    fill: |s, n| s.templates = (0..n).map(template).collect(),
    tab: Some(5),
  },
  Case {
    name: "service plan",
    fill: |s, n| {
      let items: Vec<_> = (0..n)
        .map(|i| json!({ "id": format!("i{i}"), "kind": "song", "title": format!("Item {i}"), "subtitle": "Key of G" }))
        .collect();
      let at = "2026-12-20T00:00:00.000Z";
      let plan = json!({ "schemaVersion": 1, "id": "p", "name": "P", "createdAt": at, "updatedAt": at, "items": items });
      s.active_playlist = Some(from_value(plan).unwrap());
    },
    tab: None,
  },
  Case {
    name: "slides grid",
    fill: |s, n| deck(s, n, ViewMode::Grid),
    tab: None,
  },
  Case {
    name: "slides list",
    fill: |s, n| deck(s, n, ViewMode::List),
    tab: None,
  },
];

fn song(i: usize) -> SongSummary {
  SongSummary {
    slug: format!("song-{i}"),
    title: format!("Song {i}"),
    author: Some("Someone".into()),
    tags: vec!["Praise".into()],
    slide_count: 6,
    ..SongSummary::default()
  }
}

fn presentation(i: usize) -> PresentationSummary {
  PresentationSummary {
    slug: format!("deck-{i}"),
    title: format!("Deck {i}"),
    slide_count: 6,
    updated_at: "2026-12-20T00:00:00.000Z".into(),
    ..PresentationSummary::default()
  }
}

fn template(i: usize) -> Template {
  Template {
    id: format!("t{i}"),
    name: format!("Template {i}"),
    ..default_template()
  }
}

/// `n` slides in sections of five, or of the second argument.
fn deck(state: &mut ControlState, n: usize, view: ViewMode) {
  let size: usize = std::env::args().nth(2).map_or(5, |n| n.parse().unwrap());
  let slide = |i: usize| Slide {
    id: format!("s{i}"),
    lines: vec![format!("Line one of {i}"), "Line two".into()],
    ..Slide::default()
  };
  let mut deck = default_demo_deck();
  deck.sections = (0..n / size)
    .map(|g| Section {
      id: format!("sec{g}"),
      label: format!("Verse {g}"),
      section_type: "verse".into(),
      slides: (g * size..(g + 1) * size).map(slide).collect(),
    })
    .collect();
  state.active_deck = Some(deck);
  state.view_mode = view;
}

fn clear(state: &mut ControlState) {
  state.songs.clear();
  state.presentations.clear();
  state.media_items.clear();
  state.templates.truncate(1);
  state.active_playlist = None;
  state.active_deck = None;
}

fn main() {
  let rows = std::env::args().nth(1).map_or(1000, |n| n.parse().unwrap());
  let dir = tempfile::tempdir().unwrap();
  let backend: SharedBackend = Arc::new(
    AppBackend::open(BackendOptions {
      app_data_dir: dir.path().to_path_buf(),
      bibles_dir: dir.path().join("no-bibles"),
      remote_static_dir: dir.path().join("no-remote"),
      remote_listen_on: Ipv4Addr::LOCALHOST,
      shell: Arc::new(NativeShell {
        window: Arc::new(Mutex::new(None)),
      }),
      on_event: Arc::new(|_| {}),
    })
    .unwrap(),
  );
  let handle = ControlHandle::with_backend("bench", "", false, backend).unwrap();
  let studio = Rc::clone(handle.studio());
  studio.start();
  studio.set_stage(Box::new(StageRenderer::new()));

  // The longest pause between two 1 ms ticks is the time the window did not respond.
  let last = Rc::new(Cell::new(Instant::now()));
  let longest = Rc::new(Cell::new(Duration::ZERO));
  let beat = Timer::default();
  let (l, m) = (Rc::clone(&last), Rc::clone(&longest));
  beat.start(TimerMode::Repeated, Duration::from_millis(1), move || {
    m.set(m.get().max(l.get().elapsed()));
    l.set(Instant::now());
  });

  println!("{rows} rows per list; window blocked, ms (first, second opening) and one redraw");
  let step = Cell::new(0);
  let first = Cell::new(Duration::ZERO);
  let timer = Timer::default();
  let weak = handle.window().as_weak();
  timer.start(TimerMode::Repeated, STEP, move || {
    let window: ControlWindow = weak.upgrade().unwrap();
    let at = step.replace(step.get() + 1);
    let Some(case) = CASES.get(at / 4) else {
      slint::quit_event_loop().unwrap();
      return;
    };
    let blocked = longest.get();
    // Four steps per case: close, open (first), close, open (second).
    if at.is_multiple_of(2) {
      if at % 4 == 2 {
        first.set(blocked);
      }
      studio.dispatch(|state, be| {
        clear(state);
        state.set_bottom_tab(be, BottomBinTabId::Audio); // an empty tab
      });
      if case.tab.is_some() {
        let fill = case.fill;
        studio.dispatch(move |state, _| fill(state, rows));
      }
      return;
    }
    longest.set(Duration::ZERO);
    last.set(Instant::now());
    if let Some(tab) = case.tab {
      window.set_active_bottom_tab(tab);
    } else {
      let fill = case.fill;
      studio.dispatch(move |state, _| fill(state, rows));
    }
    if at % 4 == 3 {
      let (longest, last) = (Rc::clone(&longest), Rc::clone(&last));
      let (studio, first) = (Rc::clone(&studio), first.get());
      let name = case.name;
      Timer::single_shot(STEP * 3 / 4, move || {
        let second = longest.get();
        let time = Instant::now();
        studio.dispatch(|_, _| {});
        println!(
          "{name:>14}: {:8.1} {:8.1}   redraw {:6.1}",
          ms(first),
          ms(second),
          ms(time.elapsed())
        );
        last.set(Instant::now());
      });
    }
  });
  handle.window().show().unwrap();
  slint::run_event_loop().unwrap();
}
