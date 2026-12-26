//! core::video_sync -- Pure service-video sync math and transport transitions (M32a).
//! Layer: core  Rank: 0 (imports core::media, core::service, core::types only)

use crate::media::{MediaItem, MediaKind};
use crate::service::{ServiceItem, ServiceItemKind};
use crate::types::{VideoPlaybackState, VideoPlaybackStatus};

/// Seconds jumped by the Left/Right keys while a video is live.
pub const SEEK_STEP_SEC: f64 = 5.0;

/// Output re-syncs its muted video only when it drifts further than this from the extrapolated position.
pub const DRIFT_THRESHOLD_MS: f64 = 250.0;

/// Control republishes the host element's real position this often while playing.
pub const HEARTBEAT_MS: f64 = 1000.0;

/// Keyboard action mapped while a service video is live.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoKey {
  /// Toggle play/pause.
  Toggle,
  /// Jump backward by `SEEK_STEP_SEC`.
  SeekBack,
  /// Jump forward by `SEEK_STEP_SEC`.
  SeekForward,
}

/// Result of resolving a service video item's playable source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedVideoSrc {
  /// Playable URL when resolved.
  pub src: Option<String>,
  /// Human-readable error message when missing.
  pub error: Option<String>,
}

/// Position (seconds) a view should be showing at `now_ms`.
#[must_use]
pub fn extrapolate_position_sec(pb: &VideoPlaybackState, now_ms: f64) -> f64 {
  match pb.status {
    VideoPlaybackStatus::Ended => {
      if pb.duration_sec > 0.0 {
        pb.duration_sec
      } else {
        pb.position_sec
      }
    }
    VideoPlaybackStatus::Paused => pb.position_sec,
    VideoPlaybackStatus::Playing => {
      let raw_sec = pb.position_sec + (now_ms - pb.sent_at).max(0.0) / 1000.0;
      if pb.duration_sec <= 0.0 {
        raw_sec
      } else if pb.loop_playback {
        raw_sec % pb.duration_sec
      } else {
        raw_sec.min(pb.duration_sec)
      }
    }
  }
}

/// True when the local element is further from the target than the threshold.
#[must_use]
pub fn needs_resync(local_sec: f64, target_sec: f64, threshold_ms: f64) -> bool {
  (local_sec - target_sec).abs() * 1000.0 > threshold_ms
}

/// Clamp a seek target to `[0, duration]`; an unknown duration (0) only clamps the lower bound.
#[must_use]
pub fn clamp_seek_sec(target_sec: f64, duration_sec: f64) -> f64 {
  if !target_sec.is_finite() {
    return 0.0;
  }
  let lower_bounded = target_sec.max(0.0);
  if duration_sec > 0.0 {
    lower_bounded.min(duration_sec)
  } else {
    lower_bounded
  }
}

/// Format seconds as `mm:ss`, or `h:mm:ss` from one hour; invalid or negative input is `00:00`.
#[must_use]
pub fn format_clock(sec: f64) -> String {
  let total_sec = if sec.is_finite() && sec > 0.0 {
    sec.floor() as u64
  } else {
    0
  };
  let hours = total_sec / 3600;
  let minutes = (total_sec % 3600) / 60;
  let seconds = total_sec % 60;
  if hours > 0 {
    format!("{hours}:{minutes:02}:{seconds:02}")
  } else {
    format!("{minutes:02}:{seconds:02}")
  }
}

/// Initial state when a video goes live: playing from 0, loop off, duration unknown until metadata.
#[must_use]
pub fn start_playback(src: &str, volume: f64, now_ms: f64) -> VideoPlaybackState {
  VideoPlaybackState {
    src: src.to_string(),
    status: VideoPlaybackStatus::Playing,
    position_sec: 0.0,
    sent_at: now_ms,
    duration_sec: 0.0,
    loop_playback: false,
    volume,
    muted: false,
    seek_rev: 0,
  }
}

/// Resume or start playing; from `ended` restarts at 0 (and bumps `seek_rev`).
#[must_use]
pub fn with_play(pb: &VideoPlaybackState, now_ms: f64) -> VideoPlaybackState {
  let mut next = pb.clone();
  if pb.status == VideoPlaybackStatus::Ended {
    next.status = VideoPlaybackStatus::Playing;
    next.position_sec = 0.0;
    next.sent_at = now_ms;
    next.seek_rev += 1;
  } else {
    next.status = VideoPlaybackStatus::Playing;
    next.position_sec = extrapolate_position_sec(pb, now_ms);
    next.sent_at = now_ms;
  }
  next
}

/// Freeze at the extrapolated position; an ended video stays ended.
#[must_use]
pub fn with_pause(pb: &VideoPlaybackState, now_ms: f64) -> VideoPlaybackState {
  if pb.status == VideoPlaybackStatus::Ended {
    return pb.clone();
  }
  let mut next = pb.clone();
  next.status = VideoPlaybackStatus::Paused;
  next.position_sec = extrapolate_position_sec(pb, now_ms);
  next.sent_at = now_ms;
  next
}

/// Jump to a clamped position, keeping status (an ended video becomes paused on that frame).
#[must_use]
pub fn with_seek(pb: &VideoPlaybackState, sec: f64, now_ms: f64) -> VideoPlaybackState {
  let mut next = pb.clone();
  next.status = if pb.status == VideoPlaybackStatus::Ended {
    VideoPlaybackStatus::Paused
  } else {
    pb.status
  };
  next.position_sec = clamp_seek_sec(sec, pb.duration_sec);
  next.sent_at = now_ms;
  next.seek_rev += 1;
  next
}

/// Element reached the end: loop restarts from 0, otherwise freeze on the last frame.
#[must_use]
pub fn with_ended(pb: &VideoPlaybackState, now_ms: f64) -> VideoPlaybackState {
  let mut next = pb.clone();
  if pb.loop_playback {
    next.status = VideoPlaybackStatus::Playing;
    next.position_sec = 0.0;
    next.sent_at = now_ms;
    next.seek_rev += 1;
  } else {
    next.status = VideoPlaybackStatus::Ended;
    next.position_sec = if pb.duration_sec > 0.0 {
      pb.duration_sec
    } else {
      pb.position_sec
    };
    next.sent_at = now_ms;
  }
  next
}

/// Heartbeat from the host element's real position; ignored for non-finite values and ended videos.
#[must_use]
pub fn with_reported_time(pb: &VideoPlaybackState, sec: f64, now_ms: f64) -> VideoPlaybackState {
  if !sec.is_finite() || pb.status == VideoPlaybackStatus::Ended {
    return pb.clone();
  }
  let mut next = pb.clone();
  next.position_sec = sec.max(0.0);
  next.sent_at = now_ms;
  next
}

/// Store the duration reported by element metadata; invalid or non-positive values are ignored.
#[must_use]
pub fn with_duration(pb: &VideoPlaybackState, duration_sec: f64) -> VideoPlaybackState {
  if !duration_sec.is_finite() || duration_sec <= 0.0 {
    return pb.clone();
  }
  let mut next = pb.clone();
  next.duration_sec = duration_sec;
  next
}

/// Map a keydown to a video action while a video is live; `None` when the key is not a video key.
#[must_use]
pub fn resolve_video_key(key: &str, code: &str) -> Option<VideoKey> {
  if key == " " || code == "Space" {
    return Some(VideoKey::Toggle);
  }
  if key == "ArrowLeft" {
    return Some(VideoKey::SeekBack);
  }
  if key == "ArrowRight" {
    return Some(VideoKey::SeekForward);
  }
  None
}

/// Resolve the playable source for a video service item.
#[must_use]
pub fn resolve_service_video_src(
  item: &ServiceItem,
  media_items: &[MediaItem],
) -> ResolvedVideoSrc {
  let matched = item
    .media_id
    .as_deref()
    .filter(|id| !id.is_empty())
    .and_then(|id| media_items.iter().find(|entry| entry.record.id == id));
  if matched.is_some_and(|entry| entry.missing_on_disk) {
    return ResolvedVideoSrc {
      src: None,
      error: Some(format!("Video file is missing: {}", item.title)),
    };
  }
  let src = matched
    .map(|entry| entry.media_url.as_str())
    .or(item.media_src.as_deref())
    .filter(|s| !s.is_empty());
  match src {
    Some(url) => ResolvedVideoSrc {
      src: Some(url.to_string()),
      error: None,
    },
    None => ResolvedVideoSrc {
      src: None,
      error: Some(format!("Video has no source: {}", item.title)),
    },
  }
}

/// True for a service item that plays as a full video (not an image or audio item).
#[must_use]
pub fn is_video_service_item(item: &ServiceItem) -> bool {
  item.kind == ServiceItemKind::Media && item.media_kind == Some(MediaKind::Video)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
  use super::*;
  use serde_json::json;

  fn pb() -> VideoPlaybackState {
    VideoPlaybackState {
      src: "media://clip.mp4".to_string(),
      status: VideoPlaybackStatus::Playing,
      position_sec: 10.0,
      sent_at: 1000.0,
      duration_sec: 60.0,
      loop_playback: false,
      volume: 1.0,
      muted: false,
      seek_rev: 0,
    }
  }

  #[test]
  fn video_sync_constants() {
    assert_eq!(SEEK_STEP_SEC, 5.0);
    assert_eq!(DRIFT_THRESHOLD_MS, 250.0);
    assert_eq!(HEARTBEAT_MS, 1000.0);
  }

  #[test]
  fn video_sync_extrapolate() {
    assert_eq!(extrapolate_position_sec(&pb(), 3500.0), 12.5);

    let paused = VideoPlaybackState {
      status: VideoPlaybackStatus::Paused,
      ..pb()
    };
    assert_eq!(extrapolate_position_sec(&paused, 99000.0), 10.0);

    let ended = VideoPlaybackState {
      status: VideoPlaybackStatus::Ended,
      ..pb()
    };
    assert_eq!(extrapolate_position_sec(&ended, 99000.0), 60.0);

    let ended_no_dur = VideoPlaybackState {
      status: VideoPlaybackStatus::Ended,
      duration_sec: 0.0,
      ..pb()
    };
    assert_eq!(extrapolate_position_sec(&ended_no_dur, 99000.0), 10.0);

    let near_end = VideoPlaybackState {
      position_sec: 58.0,
      sent_at: 0.0,
      ..pb()
    };
    assert_eq!(extrapolate_position_sec(&near_end, 5000.0), 60.0);

    let near_end_loop = VideoPlaybackState {
      loop_playback: true,
      ..near_end
    };
    assert_eq!(extrapolate_position_sec(&near_end_loop, 5000.0), 3.0);

    let unknown_dur = VideoPlaybackState {
      duration_sec: 0.0,
      position_sec: 5.0,
      sent_at: 0.0,
      ..pb()
    };
    assert_eq!(extrapolate_position_sec(&unknown_dur, 2000.0), 7.0);

    let behind_clock = VideoPlaybackState {
      position_sec: 0.0,
      sent_at: 5000.0,
      ..pb()
    };
    assert_eq!(extrapolate_position_sec(&behind_clock, 1000.0), 0.0);
  }

  #[test]
  fn video_sync_resync_clamp_clock() {
    assert!(!needs_resync(10.0, 10.2, 250.0));
    assert!(needs_resync(10.0, 10.3, 250.0));
    assert!(needs_resync(10.0, 9.6, 250.0));

    assert_eq!(clamp_seek_sec(-5.0, 60.0), 0.0);
    assert_eq!(clamp_seek_sec(99.0, 60.0), 60.0);
    assert_eq!(clamp_seek_sec(30.0, 60.0), 30.0);
    assert_eq!(clamp_seek_sec(99.0, 0.0), 99.0);
    assert_eq!(clamp_seek_sec(f64::NAN, 60.0), 0.0);

    assert_eq!(format_clock(42.0), "00:42");
    assert_eq!(format_clock(190.0), "03:10");
    assert_eq!(format_clock(3723.0), "1:02:03");
    assert_eq!(format_clock(f64::NAN), "00:00");
    assert_eq!(format_clock(-1.0), "00:00");
  }

  #[test]
  fn video_sync_start_play_pause() {
    assert_eq!(
      start_playback("media://a.mp4", 0.8, 5000.0),
      VideoPlaybackState {
        src: "media://a.mp4".to_string(),
        status: VideoPlaybackStatus::Playing,
        position_sec: 0.0,
        sent_at: 5000.0,
        duration_sec: 0.0,
        loop_playback: false,
        volume: 0.8,
        muted: false,
        seek_rev: 0,
      }
    );

    assert_eq!(
      with_pause(&pb(), 3500.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Paused,
        position_sec: 12.5,
        sent_at: 3500.0,
        ..pb()
      }
    );

    let ended = VideoPlaybackState {
      status: VideoPlaybackStatus::Ended,
      ..pb()
    };
    assert_eq!(with_pause(&ended, 3500.0), ended);

    let paused = VideoPlaybackState {
      status: VideoPlaybackStatus::Paused,
      position_sec: 20.0,
      ..pb()
    };
    assert_eq!(
      with_play(&paused, 9000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Playing,
        position_sec: 20.0,
        sent_at: 9000.0,
        seek_rev: 0,
        ..pb()
      }
    );

    let ended_rev2 = VideoPlaybackState {
      status: VideoPlaybackStatus::Ended,
      seek_rev: 2,
      ..pb()
    };
    assert_eq!(
      with_play(&ended_rev2, 9000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Playing,
        position_sec: 0.0,
        sent_at: 9000.0,
        seek_rev: 3,
        ..pb()
      }
    );
  }

  #[test]
  fn video_sync_seek_ended_reported() {
    let pb_rev1 = VideoPlaybackState {
      seek_rev: 1,
      ..pb()
    };
    assert_eq!(
      with_seek(&pb_rev1, 999.0, 7000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Playing,
        position_sec: 60.0,
        sent_at: 7000.0,
        seek_rev: 2,
        ..pb()
      }
    );

    let paused = VideoPlaybackState {
      status: VideoPlaybackStatus::Paused,
      ..pb()
    };
    assert_eq!(with_seek(&paused, -3.0, 7000.0).position_sec, 0.0);

    let ended = VideoPlaybackState {
      status: VideoPlaybackStatus::Ended,
      ..pb()
    };
    assert_eq!(
      with_seek(&ended, 30.0, 7000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Paused,
        position_sec: 30.0,
        sent_at: 7000.0,
        seek_rev: 1,
        ..pb()
      }
    );

    assert_eq!(
      with_ended(&pb(), 4000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Ended,
        position_sec: 60.0,
        sent_at: 4000.0,
        seek_rev: 0,
        ..pb()
      }
    );

    let looped = VideoPlaybackState {
      loop_playback: true,
      seek_rev: 4,
      ..pb()
    };
    assert_eq!(
      with_ended(&looped, 4000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Playing,
        position_sec: 0.0,
        sent_at: 4000.0,
        loop_playback: true,
        seek_rev: 5,
        ..pb()
      }
    );

    assert_eq!(
      with_reported_time(&pb(), 14.2, 6000.0),
      VideoPlaybackState {
        status: VideoPlaybackStatus::Playing,
        position_sec: 14.2,
        sent_at: 6000.0,
        seek_rev: 0,
        ..pb()
      }
    );

    assert_eq!(with_reported_time(&pb(), f64::NAN, 6000.0), pb());
    assert_eq!(with_reported_time(&ended, 14.2, 6000.0), ended);

    let unknown_dur = VideoPlaybackState {
      duration_sec: 0.0,
      ..pb()
    };
    assert_eq!(with_duration(&unknown_dur, 90.0).duration_sec, 90.0);
    assert_eq!(with_duration(&pb(), f64::NAN).duration_sec, 60.0);
    assert_eq!(with_duration(&pb(), -1.0).duration_sec, 60.0);
  }

  #[test]
  fn video_sync_keys_and_source() {
    assert_eq!(resolve_video_key(" ", "Space"), Some(VideoKey::Toggle));
    assert_eq!(resolve_video_key("a", "Space"), Some(VideoKey::Toggle));
    assert_eq!(
      resolve_video_key("ArrowLeft", "ArrowLeft"),
      Some(VideoKey::SeekBack)
    );
    assert_eq!(
      resolve_video_key("ArrowRight", "ArrowRight"),
      Some(VideoKey::SeekForward)
    );
    assert_eq!(resolve_video_key("a", "KeyA"), None);

    let item = ServiceItem {
      id: "i1".to_string(),
      kind: ServiceItemKind::Media,
      title: "Clip".to_string(),
      media_kind: Some(MediaKind::Video),
      media_id: Some("m1".to_string()),
      media_src: Some("media:///old-path.mp4".to_string()),
      ..ServiceItem::default()
    };

    let library_item: MediaItem = serde_json::from_value(json!({
      "id": "m1",
      "name": "clip.mp4",
      "filePath": "C:/media/clip.mp4",
      "kind": "video",
      "collections": [],
      "sizeBytes": 0,
      "codecStatus": "native",
      "addedAt": "",
      "mediaUrl": "media:///library-path.mp4",
      "isOutsideMediaFolder": false,
      "missingOnDisk": false
    }))
    .unwrap();

    assert_eq!(
      resolve_service_video_src(&item, std::slice::from_ref(&library_item)),
      ResolvedVideoSrc {
        src: Some("media:///library-path.mp4".to_string()),
        error: None,
      }
    );

    assert_eq!(
      resolve_service_video_src(&item, &[]),
      ResolvedVideoSrc {
        src: Some("media:///old-path.mp4".to_string()),
        error: None,
      }
    );

    let missing_item = MediaItem {
      missing_on_disk: true,
      ..library_item
    };
    assert_eq!(
      resolve_service_video_src(&item, &[missing_item]),
      ResolvedVideoSrc {
        src: None,
        error: Some("Video file is missing: Clip".to_string()),
      }
    );

    let no_src_item = ServiceItem {
      media_id: None,
      media_src: None,
      ..item.clone()
    };
    assert_eq!(
      resolve_service_video_src(&no_src_item, &[]),
      ResolvedVideoSrc {
        src: None,
        error: Some("Video has no source: Clip".to_string()),
      }
    );

    assert!(is_video_service_item(&item));
    assert!(!is_video_service_item(&ServiceItem {
      media_kind: Some(MediaKind::Image),
      ..item.clone()
    }));
    assert!(!is_video_service_item(&ServiceItem {
      kind: ServiceItemKind::Audio,
      media_kind: Some(MediaKind::Audio),
      ..item.clone()
    }));
    assert!(!is_video_service_item(&ServiceItem {
      kind: ServiceItemKind::Song,
      media_kind: None,
      ..item
    }));
  }
}
