#![allow(clippy::unwrap_used, clippy::expect_used)]

use std::collections::{BTreeMap, HashSet};

use presenting_core::portable_paths::{
  decode_media_url, is_portable_media_rel, normalize_portable_media_rel,
  remap_media_ref_to_portable, to_portable_media_ref,
};

#[test]
fn portable_rel_accepts_and_normalizes_win_and_posix_slashes() {
  assert_eq!(
    normalize_portable_media_rel("media/bg.jpg").as_deref(),
    Some("media/bg.jpg")
  );
  assert_eq!(
    normalize_portable_media_rel(r"media\sub\loop.mp4").as_deref(),
    Some("media/sub/loop.mp4")
  );
  assert_eq!(
    normalize_portable_media_rel("  ./Media//nested/./clip.mov  ").as_deref(),
    Some("media/nested/clip.mov")
  );
  assert!(is_portable_media_rel("media/worship.mp3"));
}

#[test]
fn portable_rel_rejects_traversal_absolute_drive_and_bare_dir() {
  for bad in [
    "",
    "   ",
    "media",
    "media/",
    "media/.",
    "media/../songs/a.txt",
    "../media/bg.jpg",
    "/media/bg.jpg",
    r"C:\lib\media\bg.jpg",
    "C:media/bg.jpg",
    "media/a\0b.png",
    "songs/amazing-grace/lyrics.txt",
    "media://local/C:/lib/media/bg.jpg",
  ] {
    assert_eq!(normalize_portable_media_rel(bad), None, "bad={bad:?}");
  }
}

#[test]
fn decode_media_url_handles_win32_and_posix_on_any_host() {
  assert_eq!(
    decode_media_url("media://local/C:/Users/Alice/lib/media/Sky%20Loop.mp4").as_deref(),
    Some("C:/Users/Alice/lib/media/Sky Loop.mp4")
  );
  assert_eq!(
    decode_media_url(
      "media://local/Users/alice/Library/Application%20Support/presenting-app/media/bg%231.png"
    )
    .as_deref(),
    Some("/Users/alice/Library/Application Support/presenting-app/media/bg#1.png")
  );
  assert_eq!(
    decode_media_url("media://local/home/av/lib/media/clip.mp4?v=2#t=1").as_deref(),
    Some("/home/av/lib/media/clip.mp4")
  );
  for bad in [
    "file:///C:/a.png",
    "https://example.com/a.png",
    "media://other/C:/a.png",
    "media://local/",
    "media://local/C:/lib/../secret.png",
    "media://local/C:/lib/%2E%2E/secret.png",
    "media://local/C:/a%00.png",
    "media://local/C:/a%ZZ.png",
  ] {
    assert_eq!(decode_media_url(bad), None, "bad={bad:?}");
  }
}

#[test]
fn to_portable_media_ref_converts_in_folder_win_posix_and_media_urls() {
  // Windows path (case-insensitive drive/folder match)
  assert_eq!(
    to_portable_media_ref(
      r"c:\Users\Booth\Library\Media\Loops\Amber.mp4",
      r"C:\Users\Booth\Library"
    ),
    "media/Loops/Amber.mp4"
  );
  // Windows media:// URL
  assert_eq!(
    to_portable_media_ref(
      "media://local/C:/Users/Booth/Library/media/Hero%20Still.png",
      r"C:\Users\Booth\Library"
    ),
    "media/Hero Still.png"
  );
  // POSIX path
  assert_eq!(
    to_portable_media_ref(
      "/Users/volunteer/Dropbox/ChurchLib/media/sermon/slide1.jpg",
      "/Users/volunteer/Dropbox/ChurchLib"
    ),
    "media/sermon/slide1.jpg"
  );
  // POSIX media:// URL
  assert_eq!(
    to_portable_media_ref(
      "media://local/Users/volunteer/Dropbox/ChurchLib/media/pad.mp3",
      "/Users/volunteer/Dropbox/ChurchLib"
    ),
    "media/pad.mp3"
  );
  // Already portable
  assert_eq!(
    to_portable_media_ref(r"media\sub\a.png", "/any/lib"),
    "media/sub/a.png"
  );
  // Outside media folder stays untouched (including sibling `media2/`)
  let sibling = r"C:\Users\Booth\Library\media2\a.png";
  assert_eq!(
    to_portable_media_ref(sibling, r"C:\Users\Booth\Library"),
    sibling
  );
  let external = "/Volumes/USB/video.mov";
  assert_eq!(
    to_portable_media_ref(external, "/Users/volunteer/ChurchLib"),
    external
  );
}

#[test]
fn remap_media_ref_handles_legacy_absolute_urls_and_external_map() {
  let mut explicit = BTreeMap::new();
  explicit.insert(
    r"D:\External\Clips\intro.mp4".to_string(),
    "media/intro.mp4".to_string(),
  );
  explicit.insert(
    "media://local/D:/External/Clips/intro.mp4".to_string(),
    "media/intro.mp4".to_string(),
  );
  let known: HashSet<String> = [
    "media/intro.mp4".to_string(),
    "media/loops/sky.mp4".to_string(),
    "media/Logo Banner.png".to_string(),
  ]
  .into_iter()
  .collect();

  // Direct portable ref
  assert_eq!(
    remap_media_ref_to_portable("media/loops/sky.mp4", &explicit, &known).as_deref(),
    Some("media/loops/sky.mp4")
  );
  // Explicit external path and URL (Windows case-insensitive lookup)
  assert_eq!(
    remap_media_ref_to_portable(r"d:/external/clips/intro.mp4", &explicit, &known).as_deref(),
    Some("media/intro.mp4")
  );
  assert_eq!(
    remap_media_ref_to_portable(
      "media://local/D:/External/Clips/intro.mp4",
      &explicit,
      &known
    )
    .as_deref(),
    Some("media/intro.mp4")
  );
  // Legacy presenting-app media:// URL from another OS/machine
  assert_eq!(
    remap_media_ref_to_portable(
      "media://local/Users/alice/AppData/presenting-app/media/Logo%20Banner.png",
      &explicit,
      &known
    )
    .as_deref(),
    Some("media/Logo Banner.png")
  );
  // Legacy Windows absolute path from another computer
  assert_eq!(
    remap_media_ref_to_portable(
      r"C:\Users\Alice\AppData\Roaming\presenting-app\media\loops\sky.mp4",
      &explicit,
      &known
    )
    .as_deref(),
    Some("media/loops/sky.mp4")
  );
  // Unknown path not in archive returns None
  assert_eq!(
    remap_media_ref_to_portable(r"C:\Other\unknown.png", &explicit, &known),
    None
  );
  // Traversal attempt returns None
  assert_eq!(
    remap_media_ref_to_portable("media/../songs/a.txt", &explicit, &known),
    None
  );
}
