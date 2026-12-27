//! ui::bind::media_preview -- the Media tab's preview pane on `ControlState` (React `MediaTab.tsx`
//! preview strip).
//! Layer: ui  Rank: 4 (see `ui::bind`)
//! Invariant: the pane shows the item of `preview_media_id`, whatever the tab's filters hide.

use std::rc::Rc;

use presenting_core::media::{MediaCodecStatus, MediaItem, MediaKind};
use presenting_core::types::resolve_media_loop;
use slint::ComponentHandle;

use super::Studio;
use super::media::{format_duration, format_resolution, kind_name, start_transcode, thumb_color};
use crate::state::control::ControlState;
use crate::state::output::PresentSlideOptions;
use crate::{ControlWindow, MediaBridge, MediaPreview};

/// The previewed item.
pub(super) fn previewed(state: &ControlState) -> Option<MediaItem> {
  let id = state.preview_media_id.as_deref()?;
  state
    .media_items
    .iter()
    .find(|m| m.record.id == id)
    .cloned()
}

/// Connect the pane's callbacks.
pub(super) fn wire(window: &ControlWindow, studio: &Rc<Studio>) {
  let bridge = window.global::<MediaBridge>();
  let st = Rc::clone(studio);
  bridge.on_preview_closed(move || st.dispatch(|state, _| state.set_preview_media_id(None)));
  let st = Rc::clone(studio);
  bridge.on_primary_clicked(move || {
    st.dispatch(|state, be| {
      if let Some(item) = previewed(state) {
        state.present_media_background(be, &item, &PresentSlideOptions::default());
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_add_clicked(move || {
    st.dispatch(|state, be| {
      if let Some(item) = previewed(state) {
        state.add_media_to_service(be, &item, None);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_copy_clicked(move || {
    st.dispatch(|state, be| {
      if let Some(item) = previewed(state) {
        state.copy_media_to_folder(be, &item.record.id);
      }
    });
  });
  let st = Rc::clone(studio);
  bridge.on_transcode_clicked(move || {
    st.dispatch(|state, be| {
      let Some(item) = previewed(state) else {
        return;
      };
      if state.transcode_jobs.contains_key(&item.record.id) {
        state.cancel_media_transcode(be, &item.record.id);
      } else {
        start_transcode(&item.record.id);
      }
    });
  });
}

/// React's info line: codec (or kind), size or length, loop.
fn info_line(item: &MediaItem) -> String {
  let record = &item.record;
  let image = record.kind == MediaKind::Image;
  let codec = record
    .video_codec
    .as_ref()
    .or(record.audio_codec.as_ref())
    .map_or_else(
      || kind_name(record.kind).to_uppercase(),
      |codec| codec.to_uppercase(),
    );
  let size = if image {
    format_resolution(record.width, record.height)
  } else {
    format_duration(record.duration_sec)
  };
  let looping = if image {
    ""
  } else if resolve_media_loop(record.kind, record.loop_playback) {
    "Loop"
  } else {
    "Once"
  };
  [codec.as_str(), size.as_str(), looping]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(" \u{b7} ")
}

/// Copy the state to the pane.
pub(super) fn refresh(window: &ControlWindow, state: &ControlState) {
  let bridge = window.global::<MediaBridge>();
  let Some(item) = previewed(state) else {
    bridge.set_preview(MediaPreview {
      shown: false,
      ..MediaPreview::default()
    });
    return;
  };
  let record = &item.record;
  let job = state.transcode_jobs.contains_key(&record.id);
  let needs = record.codec_status == MediaCodecStatus::NeedsTranscode;
  let transcode_label = match (record.kind, job, needs) {
    (MediaKind::Image, _, _) | (_, false, false) => "",
    (_, true, _) => "Cancel",
    (_, false, true) => "Transcode MP4",
  };
  let color = thumb_color(record.kind);
  let pane = MediaPreview {
    shown: true,
    name: record.name.as_str().into(),
    kind: kind_name(record.kind).into(),
    duration: format_duration(record.duration_sec).into(),
    info: info_line(&item).into(),
    warning: record.codec_warning.clone().unwrap_or_default().into(),
    primary_label: if record.kind == MediaKind::Audio {
      "Play Audio".into()
    } else {
      "Set Background".into()
    },
    can_copy: item.is_outside_media_folder,
    transcode_label: transcode_label.into(),
    color_a: color,
    color_b: color,
  };
  if bridge.get_preview() != pane {
    bridge.set_preview(pane);
  }
}
