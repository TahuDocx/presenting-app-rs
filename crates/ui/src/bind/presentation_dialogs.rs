//! ui::bind::presentation_dialogs -- New Presentation and Quick Text Slide dialogs (React
//! `NewPresentationModal.tsx`, `QuickSlideBar.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: a dialog is open exactly while the state says so; a failed save keeps its text.

use std::rc::Rc;

use presenting_core::js_text::js_trim;
use presenting_core::library_types::{CreatePresentationInput, CreatePresentationSlideInput};
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::{Studio, sync_rows};
use crate::state::control::ControlState;
use crate::{ControlWindow, DraftSlide, NewPresentation, QuickSlide};

/// Connect the callbacks of both dialogs.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  wire_new_presentation(window, studio);
  wire_quick_slide(window, studio);
}

/// Open or close the dialogs as the state says.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  refresh_new_presentation(window, state);
  refresh_quick_slide(window, state);
}

/// The text without the spaces around it, `None` when nothing is left.
fn filled(text: &str) -> Option<String> {
  Some(js_trim(text))
    .filter(|text| !text.is_empty())
    .map(str::to_string)
}

fn wire_new_presentation(window: &ControlWindow, studio: &Rc<Studio>) {
  let dialog = window.global::<NewPresentation>();
  let weak = window.as_weak();
  dialog.on_edited(move || {
    if let Some(window) = weak.upgrade() {
      let dialog = window.global::<NewPresentation>();
      dialog.set_can_create(filled(&dialog.get_title()).is_some());
    }
  });
  let weak = window.as_weak();
  dialog.on_add_slide(move || {
    if let Some(window) = weak.upgrade() {
      with_slides(&window, |slides| {
        slides.push(empty_slide(slides.row_count() + 1))
      });
    }
  });
  let weak = window.as_weak();
  dialog.on_remove_slide(move |index| {
    if let Some(window) = weak.upgrade() {
      with_slides(&window, |slides| {
        let index = usize::try_from(index).ok();
        if let Some(index) = index.filter(|index| *index < slides.row_count()) {
          slides.remove(index);
        }
      });
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_confirmed(move || {
    let Some(window) = weak.upgrade() else {
      return;
    };
    if let Some(input) = input(&window.global::<NewPresentation>()) {
      st.dispatch(move |state, be| {
        state.create_presentation(be, &input);
      });
    }
  });
  let st = Rc::clone(studio);
  dialog.on_cancelled(move || st.dispatch(|state, _| state.close_new_presentation_modal()));
}

/// Empty the dialog when it opens.
fn refresh_new_presentation(window: &ControlWindow, state: &ControlState) {
  let dialog = window.global::<NewPresentation>();
  if state.new_presentation_modal_open && !dialog.get_open() {
    dialog.set_title(SharedString::new());
    dialog.set_collection(SharedString::new());
    dialog.set_tags(SharedString::new());
    dialog.set_slides(ModelRc::new(VecModel::from(vec![empty_slide(1)])));
    dialog.set_can_create(false);
  }
  dialog.set_open(state.new_presentation_modal_open);
}

fn empty_slide(number: usize) -> DraftSlide {
  DraftSlide {
    label: format!("Slide {number}").into(),
    ..DraftSlide::default()
  }
}

/// Change the list of slides that `refresh_new_presentation` made.
fn with_slides(window: &ControlWindow, change: impl FnOnce(&VecModel<DraftSlide>)) {
  let slides = window.global::<NewPresentation>().get_slides();
  if let Some(slides) = slides.as_any().downcast_ref::<VecModel<DraftSlide>>() {
    change(slides);
  }
}

/// What the dialog asks for; `None` without a title. Slides without heading and body stay out.
fn input(dialog: &NewPresentation<'_>) -> Option<CreatePresentationInput> {
  let slides = dialog.get_slides();
  let slides = slides.iter().map(|slide| CreatePresentationSlideInput {
    section_label: filled(&slide.label),
    title: filled(&slide.heading),
    body: filled(&slide.body),
  });
  let slides: Vec<_> = slides
    .filter(|slide| slide.title.is_some() || slide.body.is_some())
    .collect();
  Some(CreatePresentationInput {
    title: filled(&dialog.get_title())?,
    tags: Some(dialog.get_tags().split(',').filter_map(filled).collect()),
    collections: Some(filled(&dialog.get_collection()).into_iter().collect()),
    default_template: None,
    slides: Some(slides).filter(|slides| !slides.is_empty()),
  })
}

fn wire_quick_slide(window: &ControlWindow, studio: &Rc<Studio>) {
  let dialog = window.global::<QuickSlide>();
  let weak = window.as_weak();
  dialog.on_edited(move || {
    if let Some(window) = weak.upgrade() {
      let dialog = window.global::<QuickSlide>();
      dialog.set_has_content(has_content(&dialog));
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_template_chosen(move |index| {
    let index = usize::try_from(index).unwrap_or(usize::MAX);
    let id = st.state().templates.get(index).map(|t| t.id.clone());
    if let (Some(window), Some(id)) = (weak.upgrade(), id) {
      window.global::<QuickSlide>().set_template_id(id.into());
      show_templates(&window, &st.state());
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_present_clicked(move || {
    if let Some([heading, body, template]) = weak.upgrade().and_then(|w| texts(&w)) {
      st.dispatch(move |state, be| {
        state.present_quick_slide(be, &heading, &body, Some(&template));
      });
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_save_clicked(move || {
    if let Some([heading, body, template]) = weak.upgrade().and_then(|w| texts(&w)) {
      st.dispatch(move |state, be| {
        if !state.library_lock.read_only {
          state.save_quick_slide_as_presentation(be, &heading, &body, Some(&template));
        }
      });
    }
  });
  let st = Rc::clone(studio);
  dialog.on_cancelled(move || st.dispatch(|state, _| state.close_quick_slide_modal()));
}

fn has_content(dialog: &QuickSlide<'_>) -> bool {
  filled(&dialog.get_heading()).is_some() || filled(&dialog.get_body()).is_some()
}

/// Heading, body and template id of the dialog; `None` when nothing is typed.
fn texts(window: &ControlWindow) -> Option<[String; 3]> {
  let dialog = window.global::<QuickSlide>();
  let texts = [
    dialog.get_heading(),
    dialog.get_body(),
    dialog.get_template_id(),
  ];
  has_content(&dialog).then(|| texts.map(String::from))
}

/// Empty the dialog when it opens, and keep its templates up to date.
fn refresh_quick_slide(window: &ControlWindow, state: &ControlState) {
  let dialog = window.global::<QuickSlide>();
  if state.quick_slide_open && !dialog.get_open() {
    dialog.set_heading(SharedString::new());
    dialog.set_body(SharedString::new());
    dialog.set_has_content(false);
    let template = &state.settings.library.default_templates.presentation;
    dialog.set_template_id(template.as_str().into());
  }
  if state.quick_slide_open {
    show_templates(window, state);
    dialog.set_read_only(state.library_lock.read_only);
  }
  dialog.set_open(state.quick_slide_open);
}

fn show_templates(window: &ControlWindow, state: &ControlState) {
  let dialog = window.global::<QuickSlide>();
  let names = state.templates.iter().map(|t| t.name.as_str().into());
  if let Some(names) = sync_rows(&dialog.get_template_names(), names.collect()) {
    dialog.set_template_names(names);
  }
  let chosen = dialog.get_template_id();
  let index = state.templates.iter().position(|t| chosen == t.id.as_str());
  let index = index.and_then(|index| i32::try_from(index).ok());
  dialog.set_template_index(index.unwrap_or(-1));
}
