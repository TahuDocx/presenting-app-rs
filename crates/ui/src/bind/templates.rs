//! ui::bind::templates -- Templates tab: cards, defaults, apply, new, card menu and delete dialog
//! (React `TemplatesTab.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the id waiting in the delete dialog is view state: it lives in `PENDING`.

use std::cell::RefCell;
use std::rc::Rc;

use presenting_core::ports::Backend;
use presenting_core::types::Template;
use presenting_core::workspace::TemplateContentType;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};

use super::service_menu::{menu_item, menu_separator, submenu_item, with_submenu};
use super::{RowMenu, Studio, sync_rows};
use crate::generated::{TemplateCardData, UiContextMenuItem};
use crate::state::control::ControlState;
use crate::{ControlWindow, TemplatesBridge};

/// React `SAMPLE_PREVIEW_LINES`.
const SAMPLE: [&str; 2] = [
  "Amazing grace how sweet the sound",
  "That saved a wretch like me",
];

/// "Set as Default for" rows: menu id, content type and React's label.
const DEFAULT_FOR: [(&str, TemplateContentType, &str); 4] = [
  ("default-song", TemplateContentType::Song, "Song"),
  (
    "default-scripture",
    TemplateContentType::Scripture,
    "Scripture",
  ),
  (
    "default-presentation",
    TemplateContentType::Presentation,
    "Presentation",
  ),
  (
    "default-media-text",
    TemplateContentType::MediaText,
    "Media Text",
  ),
];

thread_local! {
  /// Thread-local because a row menu only gets `ControlState`; the window lives on the UI thread.
  static PENDING: RefCell<Option<String>> = RefCell::default();
}

/// The content types whose default is `id`, in React's order.
fn badges(state: &ControlState, id: &str) -> Vec<SharedString> {
  let defaults = &state.settings.library.default_templates;
  [
    (&defaults.song, "Song"),
    (&defaults.scripture, "Scripture"),
    (&defaults.presentation, "Presentation"),
    (&defaults.media_text, "Media Text"),
  ]
  .into_iter()
  .filter(|(assigned, _)| *assigned == id)
  .map(|(_, label)| label.into())
  .collect()
}

// shortcut: the thumbnail knows five fixed layouts, so a user template is drawn centred; draw the
// real template when the output renderer can make thumbnails.
fn layout_style(id: &str) -> &'static str {
  match id {
    "lower-third" => "lower-third",
    "default-scripture" => "scripture",
    "title-card" => "title",
    "top-half" => "top-half",
    _ => "center",
  }
}

fn template_at(state: &ControlState, index: i32) -> Option<&Template> {
  usize::try_from(index)
    .ok()
    .and_then(|i| state.templates.get(i))
}

/// Copy the templates, their defaults and the delete dialog to the tab.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<TemplatesBridge>();
  let live = &state.output.output_state.template.id;
  let cards = state.templates.iter().map(|tpl| TemplateCardData {
    id: tpl.id.as_str().into(),
    name: tpl.name.as_str().into(),
    default_for: badges(state, &tpl.id).first().cloned().unwrap_or_default(),
    is_live: *live == tpl.id,
    sample_line_1: SAMPLE[0].into(),
    sample_line_2: SAMPLE[1].into(),
    layout_style: layout_style(&tpl.id).into(),
  });
  // Before the cards: a card reads its badges by position.
  let rows: Vec<Vec<SharedString>> = state
    .templates
    .iter()
    .map(|tpl| badges(state, &tpl.id))
    .collect();
  let shown: Vec<Vec<SharedString>> = slint::Model::iter(&bridge.get_badges())
    .map(|row| slint::Model::iter(&row).collect())
    .collect();
  if rows != shown {
    let models = rows
      .into_iter()
      .map(|row| ModelRc::new(VecModel::from(row)));
    bridge.set_badges(ModelRc::new(VecModel::from(models.collect::<Vec<_>>())));
  }
  if let Some(model) = sync_rows(&window.get_templates(), cards.collect()) {
    window.set_templates(model);
  }

  let defaults = &state.settings.library.default_templates;
  let names = [
    &defaults.song,
    &defaults.scripture,
    &defaults.presentation,
    &defaults.media_text,
  ]
  .map(|id| {
    let found = state.templates.iter().find(|t| t.id == *id);
    SharedString::from(found.map_or(id, |t| &t.name))
  });
  if let Some(model) = sync_rows(&bridge.get_default_names(), names.to_vec()) {
    bridge.set_default_names(model);
  }

  PENDING.with_borrow(|pending| {
    let found = pending
      .as_ref()
      .and_then(|id| state.templates.iter().find(|t| t.id == *id));
    bridge.set_delete_open(found.is_some());
    if let Some(tpl) = found {
      let text = format!(
        "Delete \"{}\" from templates/? This cannot be undone.\n\nAny content type using this \
         template will fall back to Default Center until reassigned.",
        tpl.name
      );
      bridge.set_delete_text(text.into());
    }
  });
}

/// Act on the template of card `index`.
fn on_card(
  studio: &Studio,
  index: i32,
  action: impl FnOnce(&mut ControlState, &dyn Backend, &str) + 'static,
) {
  studio.dispatch(move |state, be| {
    if let Some(id) = template_at(state, index).map(|t| t.id.clone()) {
      action(state, be, &id);
    }
  });
}

/// Connect the tab's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  PENDING.take(); // a new window has no open dialog
  let bridge = window.global::<TemplatesBridge>();
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  bridge.on_card_clicked(move |index| {
    if let Some(window) = weak.upgrade() {
      window.invoke_focus_keys();
    }
    on_card(&st, index, |state, be, id| {
      state.apply_template_to_live(be, id);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_card_double_clicked(move |index| {
    on_card(&st, index, |state, _, id| {
      state.open_template_in_edit_mode(id);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_new_clicked(move || {
    st.dispatch(|state, be| {
      state.create_template(be, None);
    });
  });
  let st = Rc::clone(studio);
  bridge.on_delete_confirmed(move || {
    st.dispatch(|state, be| {
      if let Some(id) = PENDING.take() {
        state.delete_template(be, &id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_delete_cancelled(move || {
    PENDING.take();
    st.dispatch(|_, _| {});
  });
}

/// The menu of a template card.
pub(super) const MENU: RowMenu = RowMenu {
  kind: "template",
  items,
  run,
};

fn items(state: &ControlState, index: i32) -> Vec<UiContextMenuItem> {
  if template_at(state, index).is_none() {
    return Vec::new();
  }
  let defaults = DEFAULT_FOR.map(|(id, _, label)| submenu_item(id.to_string(), label));
  vec![
    menu_item("apply-live", "Apply to Live", &[]),
    menu_item("edit-template", "Edit Template", &[]),
    menu_item("duplicate", "Duplicate", &[]),
    with_submenu(
      menu_item("set-default", "Set as Default for", &[]),
      defaults.into(),
    ),
    menu_separator(),
    UiContextMenuItem {
      danger: true,
      disabled: state.templates.len() <= 1,
      ..menu_item("delete", "Delete…", &[])
    },
  ]
}

fn run(state: &mut ControlState, be: &dyn Backend, index: i32, id: &str) {
  let Some(template) = template_at(state, index).map(|t| t.id.clone()) else {
    return;
  };
  if let Some((_, content_type, _)) = DEFAULT_FOR.into_iter().find(|(row, ..)| *row == id) {
    state.set_default_template(be, content_type, &template);
    return;
  }
  match id {
    "apply-live" => state.apply_template_to_live(be, &template),
    "edit-template" => state.open_template_in_edit_mode(&template),
    "duplicate" => {
      state.duplicate_template(be, &template);
    }
    "delete" if state.settings.library.confirm_on_delete => {
      PENDING.set(Some(template));
    }
    "delete" => {
      state.delete_template(be, &template);
    }
    _ => {}
  }
}
