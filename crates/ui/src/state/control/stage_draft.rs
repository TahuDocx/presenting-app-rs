//! presenting_ui::state::control::stage_draft -- load, edit and undo of the unsaved Stage layout (React `StageMode.tsx`).
//! Layer: ui  Rank: 3 (pure state; `core` geometry and types, `ControlState` history)
//! Invariant: the draft is a copy of the active stage layout; every edit pushes one `stage-mode`
//! history command and marks the draft dirty; a new source layout replaces the draft.

use presenting_core::geometry::{NormalizedRect, clamp_rect};
use presenting_core::types::{
  StageItem, StageItemKind, StageLayout, TextStyle, default_stage_layout,
};
use presenting_core::workspace::StudioMode;

use super::{ControlState, HistoryAction, StageDraft};
use crate::state::history::HistoryCommand;

/// History scope of the Stage mode draft (`STAGE_HISTORY_SCOPE`).
pub const STAGE_HISTORY_SCOPE: &str = "stage-mode";

/// One row of the Stage Item Palette (`PALETTE_ITEMS`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PaletteEntry {
  /// Item kind the row adds.
  pub kind: StageItemKind,
  /// Row title.
  pub title: &'static str,
  /// Label a new item gets.
  pub default_label: &'static str,
  /// Rectangle a new item gets.
  pub rect: NormalizedRect,
}

const fn entry(
  kind: StageItemKind,
  title: &'static str,
  default_label: &'static str,
  rect: (f64, f64, f64, f64),
) -> PaletteEntry {
  PaletteEntry {
    kind,
    title,
    default_label,
    rect: NormalizedRect {
      x: rect.0,
      y: rect.1,
      w: rect.2,
      h: rect.3,
    },
  }
}

/// The palette in React's order.
#[rustfmt::skip]
pub const STAGE_PALETTE: [PaletteEntry; 7] = [
  entry(StageItemKind::Current, "Current Slide", "CURRENT SLIDE", (0.025, 0.037, 0.608, 0.563)),
  entry(StageItemKind::Next, "Next Slide", "NEXT SLIDE", (0.654, 0.037, 0.321, 0.563)),
  entry(StageItemKind::Clock, "Clock (OS Locale)", "CLOCK", (0.025, 0.637, 0.296, 0.193)),
  entry(StageItemKind::Countdown, "Countdown Timer", "COUNTDOWN", (0.342, 0.637, 0.291, 0.193)),
  entry(StageItemKind::Message, "Speaker Message", "SPEAKER CUE", (0.025, 0.863, 0.95, 0.1)),
  entry(StageItemKind::Timer, "Elapsed Timer", "ELAPSED TIMER", (0.654, 0.637, 0.321, 0.193)),
  entry(StageItemKind::Text, "Custom Text", "CUSTOM LABEL", (0.35, 0.42, 0.3, 0.14)),
];

/// The kind as React spells it (`'current'`, `'next'`, ...), used in new item ids.
#[must_use]
pub fn stage_kind_name(kind: StageItemKind) -> &'static str {
  match kind {
    StageItemKind::Current => "current",
    StageItemKind::Next => "next",
    StageItemKind::Clock => "clock",
    StageItemKind::Countdown => "countdown",
    StageItemKind::Timer => "timer",
    StageItemKind::Message => "message",
    StageItemKind::Text => "text",
  }
}

/// `kindTitle(kind)`: the palette title of a kind.
#[must_use]
pub fn stage_kind_title(kind: StageItemKind) -> &'static str {
  STAGE_PALETTE
    .iter()
    .find(|entry| entry.kind == kind)
    .map_or("", |entry| entry.title)
}

/// `accentColorForKind(kind)`: the default accent colour of a kind as `#RRGGBB`.
#[must_use]
pub fn stage_accent_hex(kind: StageItemKind) -> &'static str {
  match kind {
    StageItemKind::Current => "#EC9C14",
    StageItemKind::Next => "#4284EF",
    StageItemKind::Clock => "#06B6D4",
    StageItemKind::Countdown => "#F59E0B",
    StageItemKind::Timer => "#29BE60",
    StageItemKind::Message => "#A855F7",
    StageItemKind::Text => "#ACA59A",
  }
}

/// The last `count` base-36 digits of `now_ms` (`Date.now().toString(36).slice(-count)`).
pub(super) fn base36_tail(now_ms: i64, count: usize) -> String {
  let mut rest = u64::try_from(now_ms).unwrap_or(0);
  let mut digits = Vec::new();
  loop {
    let digit = u32::try_from(rest % 36).unwrap_or(0);
    digits.push(char::from_digit(digit, 36).unwrap_or('0'));
    rest /= 36;
    if rest == 0 {
      break;
    }
  }
  digits.iter().take(count).rev().collect()
}

/// What the Inspector changes on the selected item (`Partial<StageItem>`); `None` keeps the field.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StageItemPatch {
  /// Left edge, 0..1.
  pub x: Option<f64>,
  /// Top edge, 0..1.
  pub y: Option<f64>,
  /// Width, 0..1.
  pub w: Option<f64>,
  /// Height, 0..1.
  pub h: Option<f64>,
  /// Header label.
  pub label: Option<String>,
  /// Custom text.
  pub text: Option<String>,
  /// Card fill; `Some(None)` removes it.
  pub fill: Option<Option<String>>,
  /// Border colour; `Some(None)` removes it.
  pub border_color: Option<Option<String>>,
  /// Corner radius in px.
  pub radius: Option<f64>,
  /// Font size in pt.
  pub font_size: Option<f64>,
}

impl ControlState {
  /// The active stage layout, else the first one (`source_layout`).
  fn stage_source(&self) -> StageLayout {
    self
      .stage_layouts
      .iter()
      .find(|layout| layout.id == self.active_stage_layout_id)
      .or_else(|| self.stage_layouts.first())
      .cloned()
      .unwrap_or_else(default_stage_layout)
  }

  /// Load a new draft when the source layout changed, drop it outside Stage mode (React mounts and
  /// unmounts `StageMode`); either way the `stage-mode` history is cleared.
  ///
  /// # Side Effects
  /// Replaces `stage_draft`; removes the `stage-mode` history commands.
  pub fn sync_stage_draft(&mut self) {
    if self.mode != StudioMode::Stage {
      if self.stage_draft.take().is_some() {
        self.history.clear_scope(STAGE_HISTORY_SCOPE);
      }
      return;
    }
    let source = self.stage_source();
    if self
      .stage_draft
      .as_ref()
      .is_some_and(|d| d.source == source)
    {
      return;
    }
    self.stage_draft = Some(StageDraft::load(&source));
    self.history.clear_scope(STAGE_HISTORY_SCOPE);
  }

  /// What the panel shows now: the draft, or a fresh one while the draft is out of date.
  #[must_use]
  pub fn stage_view(&self) -> StageDraft {
    let source = self.stage_source();
    match &self.stage_draft {
      Some(draft) if draft.source == source => draft.clone(),
      _ => StageDraft::load(&source),
    }
  }

  /// Edit the draft with `update`, select `next_selected` when given, mark it dirty and push the
  /// `stage-mode` history command (`commitDraftMutation`). `false` when there is no draft.
  pub(super) fn commit_stage_draft(
    &mut self,
    label: &str,
    next_selected: Option<Option<String>>,
    update: impl FnOnce(&mut StageLayout),
  ) -> bool {
    self.sync_stage_draft();
    let now_ms = self.now_ms;
    let Some(draft) = self.stage_draft.as_mut() else {
      return false;
    };
    let before = draft.layout.clone();
    let before_selected = draft.selected_id.clone();
    update(&mut draft.layout);
    if let Some(selected) = next_selected {
      draft.selected_id = selected;
    }
    draft.dirty = true;
    draft.edit_count += 1;
    let command = HistoryCommand {
      id: format!("stage-edit-{now_ms}-{}", draft.edit_count),
      label: label.to_string(),
      scope: Some(STAGE_HISTORY_SCOPE.to_string()),
      undo: HistoryAction::StageDraft {
        layout: Box::new(before),
        selected_id: before_selected,
      },
      redo: HistoryAction::StageDraft {
        layout: Box::new(draft.layout.clone()),
        selected_id: draft.selected_id.clone(),
      },
    };
    self.history.push(command);
    true
  }

  /// Select an item, or none (`setSelectedId`): palette rows and the empty canvas.
  pub fn stage_select_item(&mut self, item_id: Option<&str>) {
    self.sync_stage_draft();
    if let Some(draft) = self.stage_draft.as_mut() {
      draft.selected_id = item_id.map(str::to_string);
    }
  }

  /// A click on a canvas box. React selects it in `beginDrag`, which returns first when the library
  /// is read-only, so the click reaches the canvas and selects nothing.
  pub fn stage_click_box(&mut self, item_id: &str) {
    if self.library_lock.read_only {
      self.stage_select_item(None);
    } else {
      self.stage_select_item(Some(item_id));
    }
  }

  /// A palette row: select the item of that kind, or add one (`handlePaletteClick`). Custom Text
  /// always adds one; a read-only library adds nothing.
  pub fn stage_palette_click(&mut self, kind: StageItemKind) {
    self.sync_stage_draft();
    let read_only = self.library_lock.read_only;
    let existing = self
      .stage_draft
      .as_ref()
      .and_then(|d| d.layout.items.iter().find(|item| item.kind == kind))
      .map(|item| item.id.clone());
    if kind != StageItemKind::Text
      && let Some(id) = existing
    {
      self.stage_select_item(Some(&id));
      return;
    }
    let Some(palette) = STAGE_PALETTE.iter().find(|entry| entry.kind == kind) else {
      return;
    };
    if read_only {
      return;
    }
    let new_id = format!(
      "stage-{}-{}",
      stage_kind_name(kind),
      base36_tail(self.now_ms, 4)
    );
    let item = StageItem {
      id: new_id.clone(),
      kind,
      x: palette.rect.x,
      y: palette.rect.y,
      w: palette.rect.w,
      h: palette.rect.h,
      label: Some(palette.default_label.to_string()),
      text: (kind == StageItemKind::Text).then(|| "Stage note".to_string()),
      fill: None,
      border_color: None,
      radius: None,
      style: None,
    };
    self.commit_stage_draft(
      &format!("Add {}", palette.title),
      Some(Some(new_id)),
      |layout| layout.items.push(item),
    );
  }

  /// Change the selected item and clamp its rectangle (`handleUpdateItem`). Nothing selected or a
  /// read-only library: no change.
  pub fn stage_update_item(&mut self, patch: &StageItemPatch) {
    self.sync_stage_draft();
    let selected = self
      .stage_draft
      .as_ref()
      .and_then(|d| d.selected_id.clone());
    let Some(selected) = selected else {
      return;
    };
    if self.library_lock.read_only {
      return;
    }
    self.commit_stage_draft("Edit stage item", None, |layout| {
      for item in layout.items.iter_mut().filter(|item| item.id == selected) {
        item.x = patch.x.unwrap_or(item.x);
        item.y = patch.y.unwrap_or(item.y);
        item.w = patch.w.unwrap_or(item.w);
        item.h = patch.h.unwrap_or(item.h);
        if let Some(label) = &patch.label {
          item.label = Some(label.clone());
        }
        if let Some(text) = &patch.text {
          item.text = Some(text.clone());
        }
        if let Some(fill) = &patch.fill {
          item.fill.clone_from(fill);
        }
        if let Some(border) = &patch.border_color {
          item.border_color.clone_from(border);
        }
        if let Some(radius) = patch.radius {
          item.radius = Some(radius);
        }
        if let Some(size) = patch.font_size {
          item.style.get_or_insert_with(TextStyle::default).font_size = Some(size);
        }
        let clamped = clamp_rect(NormalizedRect {
          x: item.x,
          y: item.y,
          w: item.w,
          h: item.h,
        });
        (item.x, item.y, item.w, item.h) = (clamped.x, clamped.y, clamped.w, clamped.h);
      }
    });
  }

  /// Rename the draft (`Rename stage layout`); the name is kept as typed. The field is disabled
  /// in a read-only library, so nothing changes there.
  pub fn stage_rename_layout(&mut self, name: &str) {
    if self.library_lock.read_only {
      return;
    }
    self.commit_stage_draft("Rename stage layout", None, |layout| {
      layout.name = name.to_string();
    });
  }
}
