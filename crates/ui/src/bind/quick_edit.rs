//! ui::bind::quick_edit -- Quick Edit dialog: a song's `lyrics.txt` as text (React `QuickEditModal.tsx`).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the text lives in the dialog while it is open; only Save Lyrics writes, and a failed save
//! keeps the text.

use std::rc::Rc;

use presenting_core::content::Song;
use presenting_core::js_text::js_trim;
use presenting_core::lyrics::{
  ParseLyricsOptions, ParsedLyrics, SerializeLyricsInput, parse_lyrics_text, serialize_lyrics,
};
use slint::{ComponentHandle, SharedString};

use super::Studio;
use crate::state::control::ControlState;
use crate::{ControlWindow, QuickEdit};

fn parse(song: &Song, lyrics: &str) -> ParsedLyrics {
  let options = ParseLyricsOptions {
    max_lines_per_slide: song.max_lines_per_slide,
    section_types: song.section_types.as_ref(),
    title_fallback: Some(&song.title),
  };
  parse_lyrics_text(lyrics, &options)
}

fn format(song: &Song, lyrics: &str) -> String {
  let parsed = parse(song, lyrics);
  serialize_lyrics(&SerializeLyricsInput {
    title: Some(&parsed.title),
    author: parsed.author.as_deref(),
    key: parsed.key.as_deref(),
    ccli: parsed.ccli.as_deref(),
    copyright: parsed.copyright.as_deref(),
    sections: &parsed.sections,
  })
}

/// Show what the text gives.
fn preview(dialog: &QuickEdit<'_>, state: &ControlState) {
  let Some(song) = &state.quick_edit_song_target else {
    return;
  };
  let lyrics = dialog.get_lyrics();
  let sections = parse(song, &lyrics).sections;
  let slides: usize = sections.iter().map(|section| section.slides.len()).sum();
  dialog.set_summary(format!("{} sections \u{b7} {slides} slides", sections.len()).into());
  dialog.set_can_save(!js_trim(&lyrics).is_empty() && !state.library_lock.read_only);
}

/// Connect the dialog's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let dialog = window.global::<QuickEdit>();
  let (st, weak) = (Rc::clone(studio), window.as_weak());
  dialog.on_edited(move || {
    if let Some(window) = weak.upgrade() {
      preview(&window.global::<QuickEdit>(), &st.state());
    }
  });
  let (st, weak) = (Rc::clone(studio), window.as_weak());
  dialog.on_format_clicked(move || {
    if let Some(window) = weak.upgrade() {
      let (dialog, state) = (window.global::<QuickEdit>(), st.state());
      if let Some(song) = &state.quick_edit_song_target {
        dialog.set_lyrics(format(song, &dialog.get_lyrics()).into());
        preview(&dialog, &state);
      }
    }
  });
  let (st, weak) = (Rc::clone(studio), window.as_weak());
  dialog.on_confirmed(move || {
    let Some(window) = weak.upgrade() else {
      return;
    };
    let dialog = window.global::<QuickEdit>();
    if !dialog.get_can_save() {
      return;
    }
    let lyrics = dialog.get_lyrics();
    st.dispatch(move |state, be| {
      let slug = state.quick_edit_song_target.as_ref();
      let Some(slug) = slug.map(|song| song.slug.clone()) else {
        return;
      };
      if state.save_quick_edit_lyrics(be, &slug, &lyrics) {
        state.close_quick_edit_modal();
      }
    });
  });
  let st = Rc::clone(studio);
  dialog.on_cancelled(move || st.dispatch(|state, _| state.close_quick_edit_modal()));
}

/// Fill the field when the dialog opens, or close it.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let dialog = window.global::<QuickEdit>();
  let target = state.quick_edit_song_target.as_ref();
  if let Some(song) = target.filter(|_| !dialog.get_open()) {
    dialog.set_title(format!("Quick Edit \u{2014} {}", song.title).into());
    dialog.set_lyrics(SharedString::from(song.lyrics_raw.as_str()));
    let lines = song.max_lines_per_slide.unwrap_or(0);
    dialog.set_max_lines(i32::try_from(lines).unwrap_or(0));
  }
  preview(&dialog, state);
  dialog.set_open(target.is_some());
}
