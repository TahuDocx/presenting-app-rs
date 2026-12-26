//! ui::bind::song_dialogs -- New Song dialog and dropped lyrics files (React `NewSongModal.tsx`,
//! `SongsTab.tsx` `handleDrop`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the dialog is open exactly while the state says so; a failed save keeps its text.

use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use presenting_core::error::{AppError, AppErrorCode};
use presenting_core::js_text::js_trim;
use presenting_core::library_types::CreateSongInput;
use presenting_core::lyrics::{ParseLyricsOptions, ParsedLyrics, parse_lyrics_text};
use presenting_core::tags::append_unique_tags;
use slint::{ComponentHandle, Model, ModelRc, SharedString, VecModel};

use super::Studio;
use crate::state::control::{ControlState, NewSongDraft};
use crate::state::toasts::ToastTone;
use crate::{ControlWindow, NewSong};

/// Place of the Songs tab in the bottom bin.
const SONGS_TAB: i32 = 0;

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let dialog = window.global::<NewSong>();
  let on_dialog = |action: fn(&NewSong<'_>)| {
    let weak = window.as_weak();
    move || {
      if let Some(window) = weak.upgrade() {
        action(&window.global::<NewSong>());
      }
    }
  };
  dialog.on_edited(on_dialog(preview));
  dialog.on_add_tag(on_dialog(add_tag));
  dialog.on_tag_edited(on_dialog(|dialog| {
    if dialog.get_tag_draft().ends_with(',') {
      add_tag(dialog);
    }
  }));
  let weak = window.as_weak();
  dialog.on_remove_tag(move |index| {
    if let (Some(window), Ok(index)) = (weak.upgrade(), usize::try_from(index)) {
      let dialog = window.global::<NewSong>();
      let mut tags = tags(&dialog);
      if index < tags.len() {
        tags.remove(index);
      }
      set_tags(&dialog, tags);
    }
  });
  let st = Rc::clone(studio);
  let weak = window.as_weak();
  dialog.on_confirmed(move || {
    let Some(window) = weak.upgrade() else {
      return;
    };
    let dialog = window.global::<NewSong>();
    if dialog.get_can_create() {
      let input = input(&dialog);
      st.dispatch(move |state, be| {
        state.create_song(be, &input);
      });
    }
  });
  let st = Rc::clone(studio);
  dialog.on_cancelled(move || st.dispatch(|state, _| state.close_new_song_modal()));
}

/// Open the dialog with empty fields or the dropped lyrics, or close it.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let dialog = window.global::<NewSong>();
  if state.new_song_modal_open && !dialog.get_open() {
    let draft = state.new_song_draft.as_ref();
    dialog.set_title(draft.map_or("", |draft| &draft.title_fallback).into());
    dialog.set_lyrics(draft.map_or("", |draft| &draft.lyrics_text).into());
    let lines = state.settings.library.max_lines_per_slide;
    dialog.set_max_lines(i32::try_from(lines).unwrap_or(2));
    dialog.set_author(SharedString::new());
    dialog.set_key(SharedString::new());
    dialog.set_ccli(SharedString::new());
    dialog.set_copyright(SharedString::new());
    dialog.set_tag_draft(SharedString::new());
    set_tags(&dialog, Vec::new());
    preview(&dialog);
  }
  dialog.set_open(state.new_song_modal_open);
}

/// The text without the spaces around it, `None` when nothing is left.
fn filled(text: &str) -> Option<String> {
  Some(js_trim(text))
    .filter(|text| !text.is_empty())
    .map(str::to_string)
}

fn max_lines(dialog: &NewSong<'_>) -> Option<u32> {
  u32::try_from(dialog.get_max_lines()).ok()
}

/// Show what the lyrics give: number of slides, and hints for the empty fields.
fn preview(dialog: &NewSong<'_>) {
  let lyrics = dialog.get_lyrics();
  let title = filled(&dialog.get_title());
  let parsed = filled(&lyrics).map(|_| {
    let options = ParseLyricsOptions {
      max_lines_per_slide: max_lines(dialog),
      title_fallback: title.as_deref(),
      ..ParseLyricsOptions::default()
    };
    parse_lyrics_text(&lyrics, &options)
  });
  let sections = parsed.as_ref().map_or(&[][..], |song| &song.sections);
  let slides: usize = sections.iter().map(|section| section.slides.len()).sum();
  let summary = format!("{} sections · {slides} slides", sections.len());
  dialog.set_summary(summary.into());
  dialog.set_has_slides(slides > 0);
  dialog.set_can_create(title.is_some() || parsed.is_some());

  let hint = |read: fn(&ParsedLyrics) -> Option<&String>, example: &str| {
    let found = parsed.as_ref().and_then(read);
    let found = found.filter(|text| !text.is_empty());
    let text = found.map_or_else(|| example.to_string(), |text| format!("Auto: {text}"));
    SharedString::from(text)
  };
  dialog.set_title_hint(hint(|song| Some(&song.title), "e.g. Great Are You Lord"));
  dialog.set_author_hint(hint(|song| song.author.as_ref(), "Writer or artist"));
  dialog.set_key_hint(hint(|song| song.key.as_ref(), "e.g. G"));
  dialog.set_ccli_hint(hint(|song| song.ccli.as_ref(), "e.g. 22025"));
  let example = "Public Domain or publisher notice";
  dialog.set_copyright_hint(hint(|song| song.copyright.as_ref(), example));
}

fn tags(dialog: &NewSong<'_>) -> Vec<String> {
  dialog.get_tags().iter().map(String::from).collect()
}

fn set_tags(dialog: &NewSong<'_>, tags: Vec<String>) {
  let rows: Vec<_> = tags.into_iter().map(SharedString::from).collect();
  dialog.set_tags(ModelRc::new(VecModel::from(rows)));
}

fn add_tag(dialog: &NewSong<'_>) {
  let draft = dialog.get_tag_draft();
  if filled(&draft).is_some() {
    set_tags(dialog, append_unique_tags(&tags(dialog), &draft));
    dialog.set_tag_draft(SharedString::new());
  }
}

/// What the dialog asks for; a tag that is still being typed counts too.
fn input(dialog: &NewSong<'_>) -> CreateSongInput {
  let lyrics = dialog.get_lyrics();
  CreateSongInput {
    title: filled(&dialog.get_title()),
    max_lines_per_slide: max_lines(dialog),
    lyrics_text: filled(&lyrics).map(|_| lyrics.to_string()),
    author: filled(&dialog.get_author()),
    ccli: filled(&dialog.get_ccli()),
    key: filled(&dialog.get_key()),
    copyright: filled(&dialog.get_copyright()),
    tags: Some(append_unique_tags(&tags(dialog), &dialog.get_tag_draft())),
  }
}

fn is_txt(path: &Path) -> bool {
  path
    .extension()
    .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"))
}

impl Studio {
  /// Files from the system were dropped on the window. On the Songs tab the first `.txt` file opens
  /// the New Song dialog with its lyrics; an open one gets the lyrics, and the title when it has none.
  /// `read` gives the bytes of a file.
  ///
  /// # Side Effects
  /// Reads one file; opens or fills the dialog, or shows a toast.
  pub fn files_dropped(&self, paths: &[PathBuf], read: impl Fn(&Path) -> io::Result<Vec<u8>>) {
    let Some(window) = self.window.upgrade() else {
      return;
    };
    let is_songs =
      window.get_active_bottom_tab() == SONGS_TAB && !window.get_bottom_bin_collapsed();
    let is_open = window.global::<NewSong>().get_open();
    if !is_open && (!is_songs || window.get_dialog_open()) {
      return;
    }
    let Some(path) = paths.iter().find(|path| is_txt(path)).or(paths.first()) else {
      return;
    };
    if !is_txt(path) {
      self.dispatch(|state, _| {
        let detail = "Drop a plain-text .txt lyrics file to import a song.";
        state
          .toasts
          .push_toast(ToastTone::Warning, "Unsupported drop file", Some(detail));
      });
      return;
    }
    let name = path.file_stem().unwrap_or_default();
    let title_fallback = name.to_string_lossy().into_owned();
    let draft = read(path).map(|bytes| {
      let text = String::from_utf8_lossy(&bytes);
      let text = text.strip_prefix('\u{feff}').unwrap_or(&text);
      NewSongDraft {
        lyrics_text: text.replace("\r\n", "\n").replace('\r', "\n"),
        title_fallback,
      }
    });
    if let (true, Ok(draft)) = (is_open, &draft) {
      let dialog = window.global::<NewSong>();
      dialog.set_lyrics(draft.lyrics_text.as_str().into());
      if filled(&dialog.get_title()).is_none() {
        dialog.set_title(draft.title_fallback.as_str().into());
      }
      preview(&dialog);
      return;
    }
    self.dispatch(move |state, be| match draft {
      Ok(draft) => state.open_new_song_modal(Some(draft)),
      Err(error) => {
        let error = AppError::new(AppErrorCode::IoError, error.to_string());
        let title = "Failed to read dropped .txt file";
        state
          .toasts
          .report_app_error(be, &error, Some(title), state.now_ms);
      }
    });
  }
}
