//! ui::bind::timers -- Timers tab and its bin header button: rows, adjust pane, rename and row menu
//! (React `TimersTab.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a typed time, end message or limit is saved on Enter or before the next action of this
//! tab (React: on blur), and a field is rewritten only when its timer's own value changed.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::js_text::js_trim;
use presenting_core::ports::Backend;
use presenting_core::timers::{
  ClockStyle, FormattedTimerDisplay, format_duration_ms, format_timer_clock, parse_duration_input,
};
use presenting_core::types::{
  ClockFormat, TimerKind, TimerOverlayPosition, TimerState, TimerStatus,
};
use slint::ComponentHandle;

use super::service_menu::{icon, menu_item, menu_separator};
use super::{RowMenu, Studio, sync_rows};
use crate::generated::{TimerRowData, UiContextMenuItem};
use crate::state::control::ControlState;
use crate::state::control::timers::TimerConfigPatch;
use crate::{ControlWindow, TimersBridge};

const KINDS: [TimerKind; 4] = [
  TimerKind::Countdown,
  TimerKind::CountdownTo,
  TimerKind::Elapsed,
  TimerKind::Clock,
];
const POSITIONS: [TimerOverlayPosition; 4] = [
  TimerOverlayPosition::TopRight,
  TimerOverlayPosition::TopLeft,
  TimerOverlayPosition::BottomRight,
  TimerOverlayPosition::BottomLeft,
];
const CLOCK_FORMATS: [ClockFormat; 3] = [ClockFormat::Auto, ClockFormat::H12, ClockFormat::H24];

thread_local! {
  /// Thread-local because a row menu only gets `ControlState`; the window lives on the UI thread.
  static VIEW: RefCell<View> = RefCell::default();
}

#[derive(Default)]
struct View {
  /// The timer in the adjust pane, as last written to its fields.
  shown: Option<Shown>,
  /// Row whose rename the menu asked for.
  rename: Option<usize>,
}

/// The values the fields are made from, and the text the fields were last given or saved with.
struct Shown {
  source: TimerState,
  time: String,
  end: String,
  limit: String,
}

/// React's `useEffect` dependencies of the three drafts.
fn same_source(a: &TimerState, b: &TimerState) -> bool {
  a.id == b.id
    && a.kind == b.kind
    && a.duration_ms == b.duration_ms
    && a.target_time_text == b.target_time_text
    && a.end_message == b.end_message
    && a.elapsed_threshold_ms == b.elapsed_threshold_ms
}

impl Shown {
  fn of(timer: &TimerState) -> Self {
    let time = if timer.kind == TimerKind::CountdownTo {
      let text = timer.target_time_text.clone();
      text.unwrap_or_else(|| "10:00".to_string())
    } else {
      format_duration_ms(timer.duration_ms.unwrap_or(300_000.0) as i64)
    };
    let limit = timer.elapsed_threshold_ms.filter(|ms| *ms != 0.0);
    Self {
      source: timer.clone(),
      time,
      end: timer.end_message.clone().unwrap_or_default(),
      limit: limit.map_or_else(String::new, |ms| format_duration_ms(ms as i64)),
    }
  }
}

fn selected(state: &ControlState) -> Option<&TimerState> {
  let found = state
    .timers
    .iter()
    .find(|t| t.id == state.selected_timer_id);
  found.or_else(|| state.timers.first())
}

/// The timer the bin header starts and pauses.
fn primary(state: &ControlState) -> Option<&TimerState> {
  let chosen = state
    .timers
    .iter()
    .find(|t| t.id == state.selected_timer_id && t.kind != TimerKind::Clock);
  chosen
    .or_else(|| {
      state
        .timers
        .iter()
        .find(|t| matches!(t.kind, TimerKind::Countdown | TimerKind::CountdownTo))
    })
    .or_else(|| state.timers.first())
}

/// The selected timer when it has this kind, else the first that does.
fn of_kind(state: &ControlState, kind: TimerKind) -> Option<&TimerState> {
  let chosen = selected(state).filter(|t| t.kind == kind);
  chosen.or_else(|| state.timers.iter().find(|t| t.kind == kind))
}

fn label(timer: &TimerState) -> &str {
  timer.label.as_deref().unwrap_or(&timer.id)
}

fn display_of(state: &ControlState, timer: &TimerState, now_ms: i64) -> FormattedTimerDisplay {
  format_timer_clock(timer, now_ms, state.utc_offset_minutes, state.clock_style)
}

fn uses_12h(style: ClockStyle, timer: &TimerState) -> bool {
  match timer.clock_format.unwrap_or(ClockFormat::Auto) {
    ClockFormat::H12 => true,
    ClockFormat::H24 => false,
    ClockFormat::Auto => style.uses_12h,
  }
}

fn position_of<T: PartialEq>(list: &[T], value: &T) -> i32 {
  let found = list.iter().position(|entry| entry == value);
  found.and_then(|i| i32::try_from(i).ok()).unwrap_or(0)
}

fn entry<T: Copy>(list: &[T], index: i32) -> Option<T> {
  usize::try_from(index)
    .ok()
    .and_then(|i| list.get(i))
    .copied()
}

fn timer_at(state: &ControlState, index: i32) -> Option<TimerState> {
  let index = usize::try_from(index).ok()?;
  state.timers.get(index).cloned()
}

/// The rows and the read-only time: everything that moves with the clock.
pub(super) fn tick(window: &ControlWindow, state: &ControlState, now_ms: i64) {
  let shown = selected(state).map(|t| t.id.as_str());
  let rows = state.timers.iter().map(|timer| {
    let display = display_of(state, timer, now_ms);
    TimerRowData {
      id: timer.id.as_str().into(),
      kind: match timer.kind {
        TimerKind::Countdown => "countdown",
        TimerKind::CountdownTo => "countdownTo",
        TimerKind::Elapsed => "elapsed",
        TimerKind::Clock => "clock",
      }
      .into(),
      kind_badge: match timer.kind {
        TimerKind::Countdown => "CD",
        TimerKind::CountdownTo => "TO",
        TimerKind::Elapsed => "UP",
        TimerKind::Clock => "CLK",
      }
      .into(),
      label: label(timer).into(),
      display: display.text.into(),
      overrun: display.is_overrun,
      blinking: display.is_blinking,
      is_running: timer.status == TimerStatus::Running && timer.kind != TimerKind::Clock,
      show_output: state.is_timer_on_output(timer),
      show_stage: timer.show_on_stage,
      allow_overrun: timer.allow_overrun.unwrap_or(false),
      is_selected: shown == Some(timer.id.as_str()),
      position: "".into(), // the rows do not show it
      end_message: timer.end_message.as_deref().unwrap_or_default().into(),
    }
  });
  if let Some(model) = sync_rows(&window.get_timers(), rows.collect()) {
    window.set_timers(model);
  }
  if let Some(timer) = selected(state) {
    let bridge = window.global::<TimersBridge>();
    bridge.set_readout(display_of(state, timer, now_ms).text.into());
  }
}

/// Copy the timers to the tab and the bin header.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  tick(window, state, state.now_ms);
  let bridge = window.global::<TimersBridge>();
  let style = state.clock_style;
  let formats = state.timers.iter().map(|timer| uses_12h(style, timer));
  if let Some(model) = sync_rows(&bridge.get_clock_12h(), formats.collect()) {
    bridge.set_clock_12h(model);
  }
  let auto = if style.uses_12h {
    "Auto (12h)"
  } else {
    "Auto (24h)"
  };
  bridge.set_auto_label(auto.into());
  bridge.set_has_target(
    state
      .timers
      .iter()
      .any(|t| t.kind == TimerKind::CountdownTo),
  );
  let header = primary(state);
  bridge.set_header_visible(header.is_some_and(|t| t.kind != TimerKind::Clock));
  bridge.set_header_running(header.is_some_and(|t| t.status == TimerStatus::Running));

  VIEW.with_borrow_mut(|view| {
    if let Some(index) = view.rename.take()
      && let Some(timer) = state.timers.get(index)
    {
      bridge.set_rename_draft(label(timer).into());
      bridge.set_renaming_index(i32::try_from(index).unwrap_or(-1));
    }
    let Some(timer) = selected(state) else {
      return;
    };
    bridge.set_selected_index(position_of(
      &state.timers.iter().map(|t| &t.id).collect::<Vec<_>>(),
      &&timer.id,
    ));
    bridge.set_mode_index(position_of(&KINDS, &timer.kind));
    bridge.set_time_editable(matches!(
      timer.kind,
      TimerKind::Countdown | TimerKind::CountdownTo
    ));
    let place = timer.position.unwrap_or(TimerOverlayPosition::TopRight);
    bridge.set_placement_index(position_of(&POSITIONS, &place));
    let format = timer.clock_format.unwrap_or(ClockFormat::Auto);
    bridge.set_clock_format_index(position_of(&CLOCK_FORMATS, &format));
    bridge.set_show_out(state.is_timer_on_output(timer));
    bridge.set_show_stage(timer.show_on_stage);
    bridge.set_allow_overrun(timer.allow_overrun.unwrap_or(false));
    bridge.set_running(timer.status == TimerStatus::Running);
    let old = view.shown.as_ref();
    if !old.is_some_and(|shown| same_source(&shown.source, timer)) {
      let shown = Shown::of(timer);
      bridge.set_duration_draft(shown.time.as_str().into());
      bridge.set_end_draft(shown.end.as_str().into());
      bridge.set_threshold_draft(shown.limit.as_str().into());
      view.shown = Some(shown);
    }
  });
}

/// Save the fields the operator changed, to the timer they were written for.
fn commit(window: &ControlWindow, studio: &Studio) {
  let bridge = window.global::<TimersBridge>();
  let typed = [
    bridge.get_duration_draft().to_string(),
    bridge.get_end_draft().to_string(),
    bridge.get_threshold_draft().to_string(),
  ];
  let changed = VIEW.with_borrow_mut(|view| {
    let shown = view.shown.as_mut()?;
    let fields = [&mut shown.time, &mut shown.end, &mut shown.limit];
    let mut changed: [Option<String>; 3] = Default::default();
    for ((old, new), slot) in fields.into_iter().zip(typed).zip(&mut changed) {
      if *old != new {
        old.clone_from(&new);
        *slot = Some(new);
      }
    }
    let any = changed.iter().any(Option::is_some);
    any.then(|| (shown.source.id.clone(), changed))
  });
  if let Some((id, [time, end, limit])) = changed {
    studio.dispatch(move |state, be| {
      let Some(kind) = state.timers.iter().find(|t| t.id == id).map(|t| t.kind) else {
        return;
      };
      let countdown = matches!(kind, TimerKind::Countdown | TimerKind::CountdownTo);
      if let Some(time) = time {
        save_time(state, be, &id, kind, &time);
      }
      if let Some(end) = end.filter(|_| countdown) {
        let end = js_trim(&end);
        let patch = TimerConfigPatch {
          end_message: Some((!end.is_empty()).then(|| end.to_string())),
          ..TimerConfigPatch::default()
        };
        state.update_timer_config(be, &id, &patch, state.now_ms);
      }
      if let Some(limit) = limit.filter(|_| kind == TimerKind::Elapsed) {
        save_limit(state, be, &id, js_trim(&limit));
      }
    });
  }
}

fn save_time(state: &mut ControlState, be: &dyn Backend, id: &str, kind: TimerKind, text: &str) {
  if kind == TimerKind::CountdownTo && !js_trim(text).is_empty() {
    state.set_timer_target(be, id, text, state.now_ms);
  } else if kind == TimerKind::Countdown
    && let Some(ms) = parse_duration_input(text)
  {
    state.set_timer_duration(be, id, ms as f64, state.now_ms);
  }
}

/// An empty or zero limit switches it off; text that is no duration changes nothing.
fn save_limit(state: &mut ControlState, be: &dyn Backend, id: &str, text: &str) {
  let limit = if text.is_empty() {
    None
  } else if let Some(ms) = parse_duration_input(text) {
    (ms > 0).then_some(ms as f64)
  } else {
    return;
  };
  let patch = TimerConfigPatch {
    elapsed_threshold_ms: Some(limit),
    ..TimerConfigPatch::default()
  };
  state.update_timer_config(be, id, &patch, state.now_ms);
}

/// A click on the tab: save the typed fields, give the keyboard back, then act.
fn click(
  window: &slint::Weak<ControlWindow>,
  studio: &Studio,
  action: impl FnOnce(&mut ControlState, &dyn Backend) + 'static,
) {
  if let Some(window) = window.upgrade() {
    commit(&window, studio);
    window.invoke_focus_keys();
  }
  studio.dispatch(action);
}

/// Change the configuration of timer `index`, or of the selected one for `None`.
fn configure(
  state: &mut ControlState,
  be: &dyn Backend,
  index: Option<i32>,
  change: impl FnOnce(&TimerState) -> TimerConfigPatch,
) {
  let timer = match index {
    Some(index) => timer_at(state, index),
    None => selected(state).cloned(),
  };
  if let Some(timer) = timer {
    state.update_timer_config(be, &timer.id, &change(&timer), state.now_ms);
  }
}

/// Show or hide timer `index`, or the selected one for `None`, on the output.
fn flip_output(state: &mut ControlState, be: &dyn Backend, index: Option<i32>) {
  let timer = match index {
    Some(index) => timer_at(state, index),
    None => selected(state).cloned(),
  };
  if let Some(timer) = timer {
    state.toggle_timer_output(be, &timer.id);
  }
}

fn flip_stage(timer: &TimerState) -> TimerConfigPatch {
  TimerConfigPatch {
    show_on_stage: Some(!timer.show_on_stage),
    ..TimerConfigPatch::default()
  }
}

/// Connect the tab's and the header's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  VIEW.take(); // a new window starts with an empty tab
  let bridge = window.global::<TimersBridge>();
  // `bind!(on_x, (args) => |state, be| body)`: a click that acts on the state.
  macro_rules! bind {
    ($on:ident, ($($arg:ident),*) => |$state:ident, $be:ident| $body:expr) => {
      let st = Rc::clone(studio);
      let weak = window.as_weak();
      bridge.$on(move |$($arg),*| click(&weak, &st, move |$state, $be| $body));
    };
  }
  bind!(on_row_clicked, (index) => |state, _be| {
    if let Some(timer) = timer_at(state, index) {
      state.select_timer(&timer.id);
    }
  });
  bind!(on_play_clicked, (index) => |state, be| {
    if let Some(timer) = timer_at(state, index) {
      state.toggle_timer_start_pause(be, Some(&timer.id), state.now_ms);
    }
  });
  bind!(on_out_clicked, (index) => |state, be| flip_output(state, be, Some(index)));
  bind!(on_stage_clicked, (index) => |state, be| configure(state, be, Some(index), flip_stage));
  bind!(on_format_clicked, (index) => |state, be| {
    let style = state.clock_style;
    configure(state, be, Some(index), |timer| TimerConfigPatch {
      clock_format: Some(Some(if uses_12h(style, timer) {
        ClockFormat::H24
      } else {
        ClockFormat::H12
      })),
      ..TimerConfigPatch::default()
    });
  });
  bind!(on_kind_chosen, (index) => |state, be| {
    configure(state, be, None, |_| TimerConfigPatch {
      kind: entry(&KINDS, index),
      ..TimerConfigPatch::default()
    });
  });
  bind!(on_placement_chosen, (index) => |state, be| {
    configure(state, be, None, |_| TimerConfigPatch {
      position: entry(&POSITIONS, index).map(Some),
      ..TimerConfigPatch::default()
    });
  });
  bind!(on_clock_format_chosen, (index) => |state, be| {
    configure(state, be, None, |_| TimerConfigPatch {
      clock_format: entry(&CLOCK_FORMATS, index).map(Some),
      ..TimerConfigPatch::default()
    });
  });
  bind!(on_adjust_out_clicked, () => |state, be| flip_output(state, be, None));
  bind!(on_adjust_stage_clicked, () => |state, be| configure(state, be, None, flip_stage));
  bind!(on_overrun_clicked, () => |state, be| {
    configure(state, be, None, |timer| TimerConfigPatch {
      allow_overrun: Some(Some(!timer.allow_overrun.unwrap_or(false))),
      ..TimerConfigPatch::default()
    });
  });
  bind!(on_nudge_clicked, (minutes) => |state, be| {
    if let Some(id) = selected(state).map(|t| t.id.clone()) {
      state.nudge_timer_by_id(be, &id, i64::from(minutes) * 60_000, state.now_ms);
    }
  });
  bind!(on_preset_clicked, (minutes) => |state, be| {
    let found = of_kind(state, TimerKind::Countdown).or_else(|| state.timers.first());
    if let Some(id) = found.map(|t| t.id.clone()) {
      state.select_timer(&id);
      state.set_timer_duration(be, &id, f64::from(minutes) * 60_000.0, state.now_ms);
    }
  });
  bind!(on_target_clicked, () => |state, be| {
    if let Some(id) = of_kind(state, TimerKind::CountdownTo).map(|t| t.id.clone()) {
      state.select_timer(&id);
      state.set_timer_target(be, &id, "10:30", state.now_ms);
      state.toggle_timer_start_pause(be, Some(&id), state.now_ms);
    }
  });
  bind!(on_start_pause_clicked, () => |state, be| {
    if let Some(id) = selected(state).map(|t| t.id.clone()) {
      state.toggle_timer_start_pause(be, Some(&id), state.now_ms);
    }
  });
  bind!(on_reset_clicked, () => |state, be| {
    if let Some(id) = selected(state).map(|t| t.id.clone()) {
      state.reset_timer_by_id(be, Some(&id));
    }
  });
  bind!(on_hide_clicked, () => |state, be| {
    if let Some(id) = selected(state).map(|t| t.id.clone()) {
      state.hide_timer_by_id(be, &id);
    }
  });
  bind!(on_header_clicked, () => |state, be| {
    if let Some(id) = primary(state).map(|t| t.id.clone()) {
      state.toggle_timer_start_pause(be, Some(&id), state.now_ms);
    }
  });

  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_draft_accepted(move || {
    if let Some(window) = weak.upgrade() {
      commit(&window, &st);
    }
  });
  let st = Rc::clone(studio);
  bridge.on_rename_started(move |index| {
    VIEW.with_borrow_mut(|view| view.rename = usize::try_from(index).ok());
    st.dispatch(|_, _| {});
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_rename_committed(move || {
    let Some(window) = weak.upgrade() else {
      return;
    };
    let bridge = window.global::<TimersBridge>();
    let index = bridge.get_renaming_index();
    // Cleared first: the editor loses the focus when it goes and reports once more.
    bridge.set_renaming_index(-1);
    let name = bridge.get_rename_draft();
    st.dispatch(move |state, be| {
      if let Some(timer) = timer_at(state, index) {
        state.rename_timer(be, &timer.id, &name);
      }
    });
  });
}

/// The menu of a timer row.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "timer",
  items,
  run,
};

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  let Some(timer) = timer_at(state, index) else {
    return Vec::new();
  };
  let mut list = vec![menu_item("rename-timer", "Rename…", b""), menu_separator()];
  if timer.kind != TimerKind::Clock {
    list.push(if timer.status == TimerStatus::Running {
      menu_item("start-pause", "Pause", icon!("player-pause"))
    } else {
      menu_item("start-pause", "Start", icon!("player-play"))
    });
    list.push(menu_item("reset", "Reset", icon!("refresh")));
    list.push(menu_separator());
  }
  let output = if state.is_timer_on_output(&timer) {
    "Hide on Output"
  } else {
    "Show on Output"
  };
  let stage = if timer.show_on_stage {
    "Hide on Stage"
  } else {
    "Show on Stage"
  };
  list.push(menu_item("toggle-output", output, b""));
  list.push(menu_item("toggle-stage", stage, b""));
  let hide = menu_item("hide-everywhere", "Hide Everywhere", icon!("eye-off"));
  list.push(hide);
  list
}

fn run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(timer) = timer_at(state, index) else {
    return;
  };
  match id {
    "rename-timer" => VIEW.with_borrow_mut(|view| view.rename = usize::try_from(index).ok()),
    "start-pause" => state.toggle_timer_start_pause(be, Some(&timer.id), state.now_ms),
    "reset" => state.reset_timer_by_id(be, Some(&timer.id)),
    "toggle-output" => flip_output(state, be, Some(index)),
    "toggle-stage" => configure(state, be, Some(index), flip_stage),
    "hide-everywhere" => state.hide_timer_by_id(be, &timer.id),
    _ => {}
  }
}
