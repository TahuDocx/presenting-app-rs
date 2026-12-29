//! ui::bind::stage_mode -- Stage mode: layout picker, palette, canvas, inspector and buttons
//! (React `StageMode.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the draft lives in `ControlState`; a text field is rewritten only when the draft's
//! own value changed, so typing is never overwritten by `refresh`.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::geometry::{AlignAction, GuideOrientation};
use presenting_core::js_text::js_trim;
use presenting_core::settings::CrossItemNext;
use presenting_core::timers::{format_local_clock, format_timer_clock};
use presenting_core::types::{ClockFormat, StageItem, StageItemKind, TimerKind, TimerState};
use presenting_core::workspace::StudioMode;
use slint::{Color, ComponentHandle, Image, Model, SharedString};

use super::edit_canvas::{Place, handle_shape, row_or_none};
use super::{Studio, sync_rows};
use crate::generated::{StageBoxData, StagePaletteData};
use crate::state::control::{
  CanvasSpot, ControlState, STAGE_PALETTE, StageItemPatch, stage_accent_hex, stage_kind_title,
};
use crate::{ControlWindow, EditGuideData, EditSpot, StageBridge};

/// React `item.fill ?? '#14120E'`.
const DEFAULT_FILL: &str = "#14120E";
const ALIGNS: [AlignAction; 6] = [
  AlignAction::Left,
  AlignAction::CenterH,
  AlignAction::Right,
  AlignAction::Top,
  AlignAction::CenterV,
  AlignAction::Bottom,
];

thread_local! {
  /// Thread-local: the text each field last showed; the window lives on the UI thread.
  static SHOWN: RefCell<Shown> = RefCell::default();
}

/// What the text fields were last given.
#[derive(Default)]
struct Shown {
  name: Option<String>,
  label: Option<String>,
  custom: Option<String>,
  fill: Option<String>,
  border: Option<String>,
}

/// `Math.round(value)`.
fn round(value: f64) -> i32 {
  (value + 0.5).floor() as i32
}

/// `Math.round(fraction * 100)`.
fn percent(fraction: f64) -> i32 {
  round(fraction * 100.0)
}

/// Give `set` the text when it differs from what the field last showed.
fn write_text(shown: &mut Option<String>, text: String, set: impl FnOnce(SharedString)) {
  if shown.as_deref() != Some(text.as_str()) {
    set(text.as_str().into());
    *shown = Some(text);
  }
}

/// A CSS colour `#rgb`, `#rrggbb` or `#rrggbbaa`; any other form is not drawn (shortcut).
fn parse_color(text: &str) -> Option<Color> {
  let hex = js_trim(text).strip_prefix('#')?;
  let digits: Vec<u8> = hex
    .chars()
    .map(|c| c.to_digit(16).and_then(|d| u8::try_from(d).ok()))
    .collect::<Option<_>>()?;
  let pair = |hi: u8, lo: u8| hi * 16 + lo;
  match digits.as_slice() {
    [r, g, b] => Some(Color::from_rgb_u8(r * 17, g * 17, b * 17)),
    [r1, r2, g1, g2, b1, b2] => Some(Color::from_rgb_u8(
      pair(*r1, *r2),
      pair(*g1, *g2),
      pair(*b1, *b2),
    )),
    [r1, r2, g1, g2, b1, b2, a1, a2] => Some(Color::from_argb_u8(
      pair(*a1, *a2),
      pair(*r1, *r2),
      pair(*g1, *g2),
      pair(*b1, *b2),
    )),
    _ => None,
  }
}

fn color_or(text: Option<&str>, fallback: &str) -> Color {
  text
    .and_then(parse_color)
    .or_else(|| parse_color(fallback))
    .unwrap_or_default()
}

/// The palette position of a kind: the `kind` number of `StageBoxData`.
fn kind_number(kind: StageItemKind) -> i32 {
  let at = STAGE_PALETTE.iter().position(|entry| entry.kind == kind);
  at.and_then(|at| i32::try_from(at).ok()).unwrap_or(0)
}

/// `item.radius ?? 8`.
fn radius_of(item: &StageItem) -> f64 {
  item.radius.unwrap_or(8.0)
}

/// `item.style?.fontSize ?? 64`.
fn font_of(item: &StageItem) -> f64 {
  item
    .style
    .as_ref()
    .and_then(|s| s.font_size)
    .unwrap_or(64.0)
}

/// The clock, countdown and elapsed texts (React `clock_text`, `cd_formatted`, `elapsed_formatted`).
struct Readouts {
  clock: String,
  auto_is_12h: bool,
  countdown: String,
  countdown_blinking: bool,
  elapsed: String,
  elapsed_overrun: bool,
  elapsed_blinking: bool,
  clock_format: Option<ClockFormat>,
}

fn readouts(state: &ControlState, now_ms: i64) -> Readouts {
  let find = |kind: TimerKind| state.timers.iter().find(|timer| timer.kind == kind);
  let show = |timer: Option<&TimerState>| {
    timer.map_or_else(
      || ("00:00".to_string(), false, false),
      |t| {
        let shown = format_timer_clock(t, now_ms, state.utc_offset_minutes, state.clock_style);
        (shown.text, shown.is_overrun, shown.is_blinking)
      },
    )
  };
  let (elapsed, elapsed_overrun, elapsed_blinking) = show(find(TimerKind::Elapsed));
  let (countdown, _, countdown_blinking) =
    show(find(TimerKind::Countdown).or(state.timers.first()));
  let clock_timer = find(TimerKind::Clock);
  let clock_format = clock_timer.and_then(|timer| timer.clock_format);
  Readouts {
    clock: format_local_clock(
      now_ms,
      state.utc_offset_minutes,
      clock_format.unwrap_or(ClockFormat::Auto),
      state.clock_style,
    ),
    auto_is_12h: state.clock_style.uses_12h,
    countdown,
    countdown_blinking,
    elapsed,
    elapsed_overrun,
    elapsed_blinking,
    clock_format,
  }
}

/// The Clock Format row of Stage Behavior: `12h (03:09:28 PM)`, `Auto · 24h (15:09:28)`.
fn behavior_clock(read: &Readouts) -> String {
  let label = match read.clock_format {
    Some(ClockFormat::H12) => "12h",
    Some(ClockFormat::H24) => "24h",
    _ if read.auto_is_12h => "Auto \u{b7} 12h",
    _ => "Auto \u{b7} 24h",
  };
  format!("{label} ({})", read.clock)
}

/// The first three lines (React `slice(0, 3)`), one per row.
fn first_lines(lines: &[String]) -> String {
  lines.iter().take(3).cloned().collect::<Vec<_>>().join("\n")
}

fn body_of(state: &ControlState, item: &StageItem, read: &Readouts) -> String {
  let output = &state.output.output_state;
  match item.kind {
    StageItemKind::Current if output.content.lines.is_empty() => {
      "I once was lost, but now am found\nWas blind, but now I see".to_string()
    }
    StageItemKind::Current => first_lines(&output.content.lines),
    StageItemKind::Next => output.next_preview.as_ref().map_or_else(
      || "My chains are gone,\nI\u{2019}ve been set free".to_string(),
      |preview| first_lines(&preview.lines),
    ),
    StageItemKind::Clock => read.clock.clone(),
    StageItemKind::Countdown => read.countdown.clone(),
    StageItemKind::Timer => read.elapsed.clone(),
    StageItemKind::Message => output
      .message
      .as_ref()
      .map_or("Speaker cue / message bar".to_string(), |m| m.text.clone()),
    StageItemKind::Text => item
      .text
      .clone()
      .unwrap_or_else(|| "Custom Stage Text".to_string()),
  }
}

fn box_rows(state: &ControlState, now_ms: i64) -> Vec<StageBoxData> {
  let view = state.stage_view();
  let read = readouts(state, now_ms);
  view
    .layout
    .items
    .iter()
    .map(|item| {
      let selected = view.selected_id.as_deref() == Some(item.id.as_str());
      let is_elapsed = item.kind == StageItemKind::Timer;
      StageBoxData {
        kind: kind_number(item.kind),
        label: item
          .label
          .clone()
          .unwrap_or_else(|| stage_kind_title(item.kind).to_string())
          .to_uppercase()
          .into(),
        body: body_of(state, item, &read).into(),
        x: item.x as f32,
        y: item.y as f32,
        w: item.w as f32,
        h: item.h as f32,
        fill: color_or(item.fill.as_deref(), DEFAULT_FILL),
        accent: color_or(item.border_color.as_deref(), stage_accent_hex(item.kind)),
        radius: radius_of(item) as f32,
        selected,
        handles: selected && !state.library_lock.read_only,
        overrun: is_elapsed && read.elapsed_overrun,
        blinking: match item.kind {
          StageItemKind::Timer => read.elapsed_blinking,
          StageItemKind::Countdown => read.countdown_blinking,
          _ => false,
        },
      }
    })
    .collect()
}

/// Show `rows` on the canvas; true when it showed something else before.
fn show_boxes(bridge: &StageBridge<'_>, rows: Vec<StageBoxData>) -> bool {
  let is_new = !bridge.get_boxes().iter().eq(rows.iter().cloned());
  if let Some(model) = sync_rows(&bridge.get_boxes(), rows) {
    bridge.set_boxes(model);
  }
  if is_new {
    bridge.set_canvas_revision(bridge.get_canvas_revision().wrapping_add(1));
  }
  is_new
}

/// What the pointer is over: box and pointer shape.
fn spot(state: &ControlState, x: f32, y: f32, reach: (f32, f32)) -> EditSpot {
  let reach = (f64::from(reach.0), f64::from(reach.1));
  let view = state.stage_view();
  let (id, shape) = match state.stage_spot(f64::from(x), f64::from(y), reach) {
    CanvasSpot::Empty => (None, ""),
    CanvasSpot::Layer(id) if state.library_lock.read_only => (Some(id), ""),
    CanvasSpot::Layer(id) => (Some(id), "move"),
    CanvasSpot::Handle(handle) => (view.selected_id, handle_shape(handle)),
  };
  let items = &view.layout.items;
  let at = id.and_then(|id| items.iter().position(|item| item.id == id));
  EditSpot {
    row: row_or_none(at),
    layer_row: -1,
    shape: shape.into(),
  }
}

/// Copy the draft, the palette, the inspector and the buttons to the panel. True when the canvas shows
/// other boxes now.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) -> bool {
  let bridge = window.global::<StageBridge>();
  let view = state.stage_view();
  let read_only = state.library_lock.read_only;
  let names: Vec<SharedString> = state
    .stage_layouts
    .iter()
    .map(|layout| layout.name.as_str().into())
    .collect();
  if let Some(model) = sync_rows(&bridge.get_layout_names(), names) {
    bridge.set_layout_names(model);
  }
  let at = state
    .stage_layouts
    .iter()
    .position(|layout| layout.id == view.layout.id);
  bridge.set_layout_index(at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1));
  let palette = STAGE_PALETTE.iter().map(|entry| {
    let on_canvas = view.layout.items.iter().find(|i| i.kind == entry.kind);
    StagePaletteData {
      title: entry.title.into(),
      active: on_canvas.is_some(),
      selected: on_canvas.is_some_and(|i| view.selected_id.as_deref() == Some(i.id.as_str())),
    }
  });
  if let Some(model) = sync_rows(&bridge.get_palette(), palette.collect()) {
    bridge.set_palette(model);
  }
  let is_new = show_boxes(&bridge, box_rows(state, state.now_ms));
  let guides = state.canvas.guides.iter().map(|guide| EditGuideData {
    vertical: guide.orientation == GuideOrientation::Vertical,
    at: guide.position as f32,
    label: "".into(), // React: no tag in Stage mode
  });
  if let Some(model) = sync_rows(&bridge.get_canvas_guides(), guides.collect()) {
    bridge.set_canvas_guides(model);
  }

  let selected = view
    .selected_id
    .as_ref()
    .and_then(|id| view.layout.items.iter().find(|item| item.id == *id));
  bridge.set_has_selection(selected.is_some());
  if let Some(item) = selected {
    bridge.set_selected_title(stage_kind_title(item.kind).into());
  }
  bridge.set_is_text(selected.is_some_and(|item| item.kind == StageItemKind::Text));
  bridge.set_sel_x(selected.map_or(0, |i| percent(i.x)));
  bridge.set_sel_y(selected.map_or(0, |i| percent(i.y)));
  bridge.set_sel_w(selected.map_or(0, |i| percent(i.w)));
  bridge.set_sel_h(selected.map_or(0, |i| percent(i.h)));
  bridge.set_radius_px(selected.map_or(8, |i| round(radius_of(i))));
  bridge.set_font_pt(selected.map_or(64, |i| round(font_of(i))));
  SHOWN.with_borrow_mut(|shown| {
    write_text(&mut shown.name, view.layout.name.clone(), |text| {
      bridge.set_layout_name(text);
    });
    let label = selected.map(|i| i.label.clone().unwrap_or_default());
    write_text(&mut shown.label, label.unwrap_or_default(), |text| {
      bridge.set_header_label(text);
    });
    let custom = selected.map(|i| i.text.clone().unwrap_or_default());
    write_text(&mut shown.custom, custom.unwrap_or_default(), |text| {
      bridge.set_custom_text(text);
    });
    let fill = selected.map(|i| i.fill.clone().unwrap_or_else(|| DEFAULT_FILL.to_string()));
    write_text(&mut shown.fill, fill.unwrap_or_default(), |text| {
      bridge.set_card_fill(text);
    });
    let border = selected.map(|i| {
      let accent = stage_accent_hex(i.kind);
      i.border_color.clone().unwrap_or_else(|| accent.to_string())
    });
    write_text(&mut shown.border, border.unwrap_or_default(), |text| {
      bridge.set_border_color(text);
    });
  });

  bridge.set_behavior_clock(behavior_clock(&readouts(state, state.now_ms)).into());
  let cross = match state.settings.library.cross_item_next {
    CrossItemNext::NextItem => "Show Next Item",
    CrossItemNext::Blank => "Show Blank",
  };
  bridge.set_behavior_cross_item(cross.into());
  let monitor = state
    .displays
    .iter()
    .find(|d| state.settings.machine.stage_monitor.as_deref() == Some(d.id.as_str()))
    .map_or("Automatic (next free display)", |d| d.label.as_str());
  bridge.set_behavior_monitor(monitor.into());
  bridge.set_read_only(read_only);
  bridge.set_dirty(view.dirty);
  bridge.set_delete_layout_disabled(read_only || state.stage_layouts.len() <= 1);
  bridge.set_remove_item_disabled(read_only || selected.is_none() || view.layout.items.len() <= 1);
  is_new
}

/// The clock and the timers move on: redraw the canvas texts (the window calls it four times a second).
pub(super) fn tick(window: &ControlWindow, state: &ControlState, now_ms: i64) {
  if state.mode != StudioMode::Stage {
    return;
  }
  let bridge = window.global::<StageBridge>();
  show_boxes(&bridge, box_rows(state, now_ms));
  bridge.set_behavior_clock(behavior_clock(&readouts(state, now_ms)).into());
}

/// The selected item of the draft.
fn selected_item(state: &ControlState) -> Option<StageItem> {
  let view = state.stage_view();
  let id = view.selected_id?;
  view.layout.items.into_iter().find(|item| item.id == id)
}

/// The text fields have no disabled look or state (React disables them): when the draft cannot take
/// the typed text, forget what the fields show, so the redraw puts the draft's texts back.
fn put_back_rejected(state: &ControlState, needs_item: bool) {
  if state.library_lock.read_only || (needs_item && selected_item(state).is_none()) {
    SHOWN.take();
  }
}

/// The patch for a radius or font number, unless it is the value shown (React's stepper button is
/// disabled at its limit, so no change event is sent).
fn style_patch(state: &ControlState, radius: bool, value: i32) -> Option<StageItemPatch> {
  let item = selected_item(state)?;
  let (shown, min, max) = if radius {
    (radius_of(&item), 0, 48)
  } else {
    (font_of(&item), 16, 140)
  };
  let value = f64::from(value.clamp(min, max));
  if value == shown {
    return None;
  }
  Some(if radius {
    StageItemPatch {
      radius: Some(value),
      ..StageItemPatch::default()
    }
  } else {
    StageItemPatch {
      font_size: Some(value),
      ..StageItemPatch::default()
    }
  })
}

/// The patch for one of X, Y, W, H unless it is the value shown (same rule as `style_patch`).
fn bounds_patch(state: &ControlState, field: i32, value: i32) -> Option<StageItemPatch> {
  let item = selected_item(state)?;
  let (shown, min) = match field {
    0 => (percent(item.x), 0),
    1 => (percent(item.y), 0),
    2 => (percent(item.w), 4),
    3 => (percent(item.h), 4),
    _ => return None,
  };
  let value = value.clamp(min, 100);
  if value == shown {
    return None;
  }
  let fraction = Some(f64::from(value) / 100.0);
  let mut patch = StageItemPatch::default();
  match field {
    0 => patch.x = fraction,
    1 => patch.y = fraction,
    2 => patch.w = fraction,
    _ => patch.h = fraction,
  }
  Some(patch)
}

/// Connect the pointer on the canvas.
fn wire_canvas(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<StageBridge>();
  let st = Rc::clone(studio);
  // The last argument only makes Slint ask again when it changes.
  bridge.on_canvas_spot(move |x, y, reach_x, reach_y, _revision| {
    let state = st.state.try_borrow();
    state.map_or_else(
      |_| EditSpot::default(),
      |state| spot(&state, x, y, (reach_x, reach_y)),
    )
  });
  let st = Rc::clone(studio);
  bridge.on_canvas_drawn(move |_revision| {
    st.canvas_drawn();
    Image::default()
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_canvas_pressed(move |x, y, reach_x, reach_y| {
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys(); // so that Ctrl+Z undoes the drag
    }
    let reach = (f64::from(reach_x), f64::from(reach_y));
    st.dispatch(move |state, _| state.stage_press(f64::from(x), f64::from(y), reach));
  });
  let st = Rc::clone(studio);
  bridge.on_canvas_dragged(move |x, y, snaps| {
    st.canvas_moved(Place {
      x: f64::from(x),
      y: f64::from(y),
      snaps,
      shows_safe_area: false,
    });
  });
  let st = Rc::clone(studio);
  bridge.on_canvas_released(move || {
    st.canvas_catch_up();
    st.dispatch(|state, _| state.stage_release());
  });
}

/// Connect the panel's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  SHOWN.take(); // a new window shows nothing yet
  let bridge = window.global::<StageBridge>();
  let st = Rc::clone(studio);
  bridge.on_layout_selected(move |index| {
    st.dispatch(move |state, be| {
      let id = usize::try_from(index)
        .ok()
        .and_then(|at| state.stage_layouts.get(at))
        .map(|layout| layout.id.clone());
      if let Some(id) = id {
        state.select_stage_layout(be, &id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_layout_name_edited(move |text| {
    st.dispatch(move |state, _| {
      put_back_rejected(state, false);
      state.stage_rename_layout(&text);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_new_clicked(move || st.dispatch(|state, be| state.stage_new_layout(be)));
  let st = Rc::clone(studio);
  bridge.on_copy_clicked(move || st.dispatch(|state, be| state.stage_copy_layout(be)));
  let st = Rc::clone(studio);
  bridge.on_delete_layout_clicked(move || {
    st.dispatch(|state, be| state.stage_request_delete_layout(be));
  });
  let st = Rc::clone(studio);
  bridge.on_remove_item_clicked(move || {
    st.dispatch(|state, _| {
      if let Some(id) = state.stage_view().selected_id {
        state.stage_delete_item(&id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_save_clicked(move || {
    st.dispatch(|state, be| {
      state.stage_save_layout(be);
    });
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_palette_clicked(move |index| {
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys();
    }
    st.dispatch(move |state, _| {
      let entry = usize::try_from(index)
        .ok()
        .and_then(|at| STAGE_PALETTE.get(at));
      if let Some(entry) = entry {
        state.stage_palette_click(entry.kind);
      }
    });
  });
  wire_canvas(window, studio);
  let st = Rc::clone(studio);
  bridge.on_bounds_changed(move |field, value| {
    st.dispatch(move |state, _| {
      if let Some(patch) = bounds_patch(state, field, value) {
        state.stage_update_item(&patch);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_align_clicked(move |index| {
    st.dispatch(move |state, _| {
      if let Some(action) = usize::try_from(index).ok().and_then(|at| ALIGNS.get(at)) {
        state.stage_align_item(*action);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_header_label_edited(move |text| {
    st.dispatch(move |state, _| {
      put_back_rejected(state, true);
      state.stage_update_item(&StageItemPatch {
        label: Some(text.to_string()),
        ..StageItemPatch::default()
      });
    });
  });
  let st = Rc::clone(studio);
  bridge.on_custom_text_edited(move |text| {
    st.dispatch(move |state, _| {
      put_back_rejected(state, true);
      state.stage_update_item(&StageItemPatch {
        text: Some(text.to_string()),
        ..StageItemPatch::default()
      });
    });
  });
  let st = Rc::clone(studio);
  bridge.on_card_fill_edited(move |text| {
    st.dispatch(move |state, _| {
      put_back_rejected(state, true);
      let fill = js_trim(&text);
      state.stage_update_item(&StageItemPatch {
        fill: Some((!fill.is_empty()).then(|| fill.to_string())),
        ..StageItemPatch::default()
      });
    });
  });
  let st = Rc::clone(studio);
  bridge.on_border_color_edited(move |text| {
    st.dispatch(move |state, _| {
      put_back_rejected(state, true);
      let color = js_trim(&text);
      state.stage_update_item(&StageItemPatch {
        border_color: Some((!color.is_empty()).then(|| color.to_string())),
        ..StageItemPatch::default()
      });
    });
  });
  let st = Rc::clone(studio);
  bridge.on_radius_changed(move |value| {
    st.dispatch(move |state, _| {
      if let Some(patch) = style_patch(state, true, value) {
        state.stage_update_item(&patch);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_font_changed(move |value| {
    st.dispatch(move |state, _| {
      if let Some(patch) = style_patch(state, false, value) {
        state.stage_update_item(&patch);
      }
    });
  });
}
